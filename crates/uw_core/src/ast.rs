//! Syntax tree of the UW core language v0 (docs/dil/CORE-v0.md §3). This file is the contract between
//! the parser (`parse.rs`) and the lowering (`lower.rs`): change it only together with the spec.

use std::collections::BTreeMap;

/// Byte span in the source file plus the 1-based line, for messages (`file:line`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub line: u32,
}

/// Identity of one expression node, the key of the checker's type side table (`check::Types`,
/// ROADMAP B0.4). Assigned by `check`'s walk in this stage; stable AST ids come with its later half.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct ExprId(pub u32);

#[derive(Debug, Clone, PartialEq)]
pub struct File {
    /// `main` for main.uw, else the feature name (file stem).
    pub feature: String,
    /// The part of the file's engine names after `uw_` (C1.2k, DIL_V1 §9): its module path with `_` for the
    /// dots (`features/sistemler/stamina.uw` → `sistemler_stamina`, so `uw_sistemler_stamina_drain`;
    /// `lib/sight.uw` → `lib_sight`). `parse` sets it to `feature`; the project build sets the path's one
    /// (or the one `slots.lock` keeps for the file, C1.4). Code still names the file by `feature`.
    pub module: String,
    pub items: Vec<Item>,
    /// The `import` lines of this file, in written order: `import a.b` / `import a.b as x`.
    pub imports: Vec<Import>,
    /// The name each import binds in this file → the feature name of the file it names (`stamina.MAX`:
    /// `stamina` is the bound name, the value its target's feature). `parse` fills the default (the last
    /// part of the path); the project build replaces it with the resolved target's feature, so two
    /// files of one name in different folders each resolve to their own feature.
    pub bindings: BTreeMap<String, String>,
    /// The file as shown (`features/mill.uw`, `std/ui.uw`) and its text: `--debug` writes a condition's own
    /// words into the line it prints in game (`[uw features/mill.uw:20] … player.gold >= 500 -> NO`).
    pub path: String,
    pub source: String,
    /// What the parser saw that builds but does nothing (C2.5: a `when` block with nothing in it, a listener
    /// with an empty body inside `when`, a `when false`); the lowering adds them to its warnings.
    pub warnings: Vec<crate::Error>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Const {
        name: Ident,
        value: Expr,
        span: Span,
        /// True for a top-level `let`: a live, read-only name (C4.3 / K10). `false` for `const`,
        /// whose value is fixed at compile time.
        live: bool,
    },
    Var(VarDecl),
    /// `fn NAME(a, b: agent) { … }`: `param_kinds[i]` is the kind written after parameter `i` (`: agent`), if any.
    /// `ret_kind` is the kind written after the parameters (`fn panel(…): ui`): the function returns an object.
    /// `ret_tuple` is a tuple written there instead (`fn split(…): (agent, number)`, DIL_V1 §4.5): one kind per
    /// value the function gives (`number` for a number); empty when none is written.
    Fn {
        /// `inline fn`: the body is written into each call (no script, no 15-argument limit; B3.5).
        inline: bool,
        name: Ident,
        params: Vec<Ident>,
        param_kinds: Vec<Option<Ident>>,
        /// `mult: number = 1`: the value a parameter takes when the call leaves it out (a plain value).
        param_defaults: Vec<Option<Expr>>,
        ret_kind: Option<Ident>,
        ret_tuple: Vec<Ident>,
        /// `fn patrol() max 8 { … }` (DIL_V1 §11): how many copies of a flow may run at once (1 when not written).
        max: Option<Expr>,
        body: Block,
        span: Span,
    },
    /// `event quest_done(q: number)` (DIL_V1 §10): an event of the modder's own, raised with `emit`, heard with `on`.
    Event {
        name: Ident,
        params: Vec<Ident>,
        param_kinds: Vec<Option<Ident>>,
        span: Span,
    },
    /// `on <event> (<bound>)? (when <cond>)? (max <n>)? { … }` (`max` also read before `when`)
    /// `bound_kind` is the kind written after the bound name (`on mission.agent_hit(a: agent)`).
    /// `more` are the names after the first: an event of the modder's own may give several values
    /// (`on quest_done(q, giver)`). `max` (D5k-b): how many copies of this listener may run at once
    /// when its body `wait`s (the listener is then an unnamed flow, DIL_V1 §11; 1 when not written).
    On {
        event: Path,
        bound: Option<Ident>,
        bound_kind: Option<Ident>,
        more: Vec<(Ident, Option<Ident>)>,
        when: Option<Expr>,
        max: Option<Expr>,
        body: Block,
        span: Span,
    },
    /// `every <duration> { … }`: runs again and again on the game clock (hours, days, weeks) or the
    /// mission clock (seconds, minutes), CORE-v0 §4 "Time".
    /// `every <period> (when c)? { … }`; `when` is also the condition of a `when c { }` block around it.
    Every {
        period: Expr,
        when: Option<Expr>,
        body: Block,
        span: Span,
    },
    /// `screen NAME { on load { … } on event_state_change(o) { … } }`: a presentation the modder builds with
    /// the kit's overlay operations; opened with `presentation.start(NAME)`.
    /// `fields` are the presentation record's own fields by their kit names (`background_mesh = mesh.load_window`).
    Screen {
        name: Ident,
        fields: Vec<(Ident, Expr)>,
        handlers: Vec<ScreenOn>,
        span: Span,
    },
    /// `menu NAME { text = "…" on enter { … } option ID "Text" when <cond> { … } }`: a game menu (the kit's
    /// `game_menus` record), opened with `NAME.jump()`.
    Menu {
        name: Ident,
        fields: Vec<(Ident, Expr)>,
        handlers: Vec<ScreenOn>,
        options: Vec<MenuOption>,
        span: Span,
    },
    /// `extend menu.camp { option … }`: options added to a kit menu, after its own, unless an option's
    /// [`MenuOption::place`] says otherwise. The top-level `new menu.<menu>.<option> before …` form
    /// (ROADMAP E4) lowers to this same item with one option, so the checker and the lowering treat both
    /// spellings alike.
    Extend {
        target: Path,
        options: Vec<MenuOption>,
        span: Span,
    },
    /// `talk <from> -> <to> "Text" (when <cond>)? { … }` (the other side says it) or `reply …` (the player picks it):
    /// one line of the kit's dialog table, put in front of the kit's own lines of state `<from>`.
    Talk {
        player: bool,
        from: Ident,
        to: Ident,
        text: Expr,
        when: Option<Expr>,
        body: Block,
        span: Span,
    },
    /// `new troop river_guard like swadian_recruit { name = "River Guard" … }`: a new record of a kit table, a copy of
    /// one of its records with the written fields changed (U6, ROADMAP C5.3). `body` is the written fields, each a
    /// field name with its UW expression. The older kit-layout spelling `field value` (each field on its own line,
    /// as `uw new --from native` writes and kit-meta/records describes) is read as the same field with that value,
    /// so existing files keep their meaning; a `[...]` value is a [`Expr::Tuple`] of its items.
    NewRecord {
        kind: Ident,
        id: Ident,
        like: Ident,
        body: Vec<(Ident, Expr)>,
        /// `on <event> { … }` / `every <period> { … }` written between the fields (ROADMAP C5.4): the
        /// record's own handlers. They are not fields — the record layer never sees them (the declaration
        /// renders `body` alone, so no handler code can leak into the kit-layout text) — and only a
        /// `mission_template` record makes sense of them: the lowering turns each into a trigger of that
        /// template alone. Kept apart from `body` because a handler is a statement block, which no
        /// [`Expr`] can carry; the parser reads them with the same `on`/`every` readers as the top level.
        handlers: Vec<RecordHandler>,
        span: Span,
    },
    /// `class Camp max 16 { nights = 0; owner: troop }` (DIL_V1 §8): a kind of the modder's own. Its methods
    /// (`fn rest(self) { … }`) are written out as plain functions `Camp__rest(self: Camp, …)` next to it.
    Class {
        name: Ident,
        max: Expr,
        fields: Vec<ClassField>,
        span: Span,
    },
    /// `override script.x { … }`, `override script.x when false`, `override script.game_x(a) -> number { … }`
    /// (DIL_V1 §14): a Native entry changed by its name. `answer` names the plain function the parser made of a
    /// `-> kind` body (`override__game_x`); `disable` is `when false`.
    ///
    /// The same verb changes any Native entry by its path (ROADMAP E11): `override menu.camp { … }` (its enter
    /// block), `override menu.camp.camp_wait_here "Text" when c { … }` (an option), `override dialog.start[3] …`
    /// (the 4th Native line of a dialog state, K8), `override troop.swadian_recruit { level 22 }` (a record: the
    /// braces hold the kit's record layout as written, kept in `record`). `index` is the `[n]` after the path,
    /// `text` the quoted text, `when` a condition other than `false`.
    Override {
        target: Path,
        index: Option<(i64, Span)>,
        params: Vec<Ident>,
        param_kinds: Vec<Option<Ident>>,
        answer: Option<Ident>,
        text: Option<Expr>,
        when: Option<Expr>,
        disable: bool,
        body: Option<Block>,
        record: Option<String>,
        span: Span,
    },
}

/// One field of a `class`: `nights = 0`, `owner: troop`, `ready: bool = true`.
#[derive(Debug, Clone, PartialEq)]
pub struct ClassField {
    pub name: Ident,
    pub ty: Option<Ident>,
    /// `items: list[4] (of troop)`: the list's size and element kind (C3.3).
    pub size: Option<Expr>,
    pub of: Option<Ident>,
    pub default: Option<Expr>,
    pub span: Span,
}

/// One option of a menu: `option ID "Text" (when <cond>)? { … }`. The text may show values (`"Rest ({h} h)"`);
/// the option is listed only while `when` holds; the block runs when the player picks it.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuOption {
    pub id: Ident,
    pub text: Expr,
    pub when: Option<Expr>,
    pub body: Block,
    /// Where the option goes in its (kit) menu's list: the end, unless `new menu.<m>.<o> before|after …`
    /// said otherwise (ROADMAP E4). The anchor is the written path (`menu.<m>.<anchor>` or DIL_V1's
    /// `menu.<m>.option.<anchor>`); the lowering keeps its last part, the anchor option's bare name.
    pub place: OptionPlace,
    pub span: Span,
}

/// Where a new menu option is placed in the existing list (DIL_V1 §12.1: written `before <path>`, absent
/// means the end). `After` is the same word the grammar-2 surface already uses (`after town_1`).
#[derive(Debug, Clone, PartialEq)]
pub enum OptionPlace {
    /// No `before`/`after` written: appended after the menu's own options.
    End,
    /// `after <anchor>`: right behind the anchor option.
    After(Path),
    /// `before <anchor>`: right in front of the anchor option.
    Before(Path),
}

/// One handler written inside a `new` record's body (ROADMAP C5.4): `on <event> (<bound>: <kind>)?
/// (when …)? { … }` or `every <period> (when …)? { … }`, the same shapes as the top-level items of
/// those names (the parser reuses their readers and rejects `max` and extra bound names, as a screen's
/// events do). A mission template's `on` names the bare trigger (`agent_hit`, or `mission.agent_hit`).
#[derive(Debug, Clone, PartialEq)]
pub enum RecordHandler {
    On {
        event: Path,
        bound: Option<Ident>,
        bound_kind: Option<Ident>,
        when: Option<Expr>,
        body: Block,
        span: Span,
    },
    Every {
        period: Expr,
        when: Option<Expr>,
        body: Block,
        span: Span,
    },
}

/// One event of a screen: `on <event> (<bound>)? { … }`; the bound name gets the event's overlay.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenOn {
    pub event: Path,
    pub bound: Option<Ident>,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VarDecl {
    /// `None` for a feature variable, `Some(kind)` for `var agent.stamina`.
    pub kind: Option<Ident>,
    pub name: Ident,
    pub init: Option<Expr>,
    /// `in lo..hi`
    pub range: Option<(Expr, Expr)>,
    /// `: list[10]`: the written type, if any.
    pub ty: Option<TypeExpr>,
    pub span: Span,
}

/// A written type: `list[10]` (a fixed number of elements), later `text`, a kind.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeExpr {
    pub name: Ident,
    /// `[10]`
    pub size: Option<Expr>,
    /// `list[4] of ui`: the kind of object every element holds.
    pub of: Option<Ident>,
    /// `text max 256`: for how many objects a text field is kept (B2.3).
    pub max: Option<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ident {
    pub text: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    pub parts: Vec<Ident>,
    pub span: Span,
}

/// One `import` line: `path` is the dotted path (`a.b` → `a/b.uw` from the project root, or the older
/// `features/a/b.uw`), and `alias` the name written after `as`, if any.
#[derive(Debug, Clone, PartialEq)]
pub struct Import {
    pub path: Path,
    /// `as x`: the name this file binds the module to; `None` binds the last part of `path`.
    pub alias: Option<Ident>,
}

impl Import {
    /// The name this import binds in its file: the `as` name, else the path's last part.
    pub fn bound_ident(&self) -> Option<&Ident> {
        self.alias.as_ref().or_else(|| self.path.parts.last())
    }

    /// The name this import binds in its file (`x` for `as x`, else the path's last part).
    pub fn bound_name(&self) -> Option<&str> {
        self.bound_ident().map(|ident| ident.text.as_str())
    }
}

pub type Block = Vec<Stmt>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignOp {
    Set,
    Add,
    Sub,
    Mul,
    Div,
    /// `%=`: the remainder.
    Rem,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Let {
        name: Ident,
        value: Expr,
        span: Span,
    },
    /// `let (a, b) = f()`: one name per value of a tuple (DIL_V1 §4.5).
    LetTuple {
        names: Vec<Ident>,
        value: Expr,
        span: Span,
    },
    /// `let l: list[8] of number` (DIL_V1 §22 B1): a function-local list in static per-function storage,
    /// starting at 0. `init` is the `[…]` elements written as an [`Expr::Tuple`] when an initializer was
    /// written (`let l: list[8] of number = [1, 2]`); any other written initializer is refused at lowering.
    LetList {
        name: Ident,
        ty: TypeExpr,
        init: Option<Expr>,
        span: Span,
    },
    Assign {
        place: Path,
        op: AssignOp,
        value: Expr,
        span: Span,
    },
    /// `cells[i] = v` (also `+=` …): one element of a list.
    /// `list[i] = v`, or `list[i].position = v` (`field` holds the names after the element).
    SetIndex {
        list: Path,
        index: Expr,
        field: Vec<Ident>,
        op: AssignOp,
        value: Expr,
        span: Span,
    },
    Call(Call),
    If {
        cond: Expr,
        then: Block,
        otherwise: Option<Block>,
        span: Span,
    },
    /// `for x in <what> (where <cond>)? { … }`. `<what>` is a range (`0..10`, kept as a two-item tuple) or a kind
    /// (`agent`, `troop`, `prop_instance(scene_prop.x)`): every object of that kind.
    For {
        var: Ident,
        iter: Expr,
        filter: Option<Expr>,
        body: Block,
        span: Span,
    },
    /// `while <cond> (max <count>)? { … }` inside a block: a loop of at most `max` turns (a default cap without it).
    While {
        cond: Expr,
        max: Option<Expr>,
        body: Block,
        span: Span,
    },
    /// `break`: leaves the innermost `for`/`while`.
    Break {
        span: Span,
    },
    /// `continue`: ends this turn of the innermost `for`/`while`.
    Continue {
        span: Span,
    },
    Return {
        value: Option<Expr>,
        span: Span,
    },
    /// `after <duration> { … }` as a statement: runs the block once, that long from now. The
    /// `(as NAME)?` tail is kept for now but the parser no longer reads it (D4k: it is the old
    /// spelling, refused with the `flow` form as the answer), so `name` is always `None` today.
    After {
        delay: Expr,
        name: Option<Ident>,
        body: Block,
        span: Span,
    },
    /// `cancel NAME`: a pending `after … as NAME` does not run. Kept for now; the parser no
    /// longer reads the statement (D4k refuses it, pointing at `NAME.cancel()`).
    Cancel {
        name: Ident,
        span: Span,
    },
    /// `wait …` (DIL_V1 §11): the function around it is a flow; it goes on from here later.
    Wait {
        what: Wait,
        span: Span,
    },
    /// `start f(x)` on its own line: the flow runs alongside, its handle is not kept.
    Start {
        call: Call,
        span: Span,
    },
    /// `emit quest_done(3)`: every listener of the modder's own event runs now, in import order.
    Emit {
        call: Call,
        span: Span,
    },
    /// `ms { … }` (DIL_V1 §18, ROADMAP G2): the raw escape hatch — Module System operation tuples written
    /// verbatim, lowered to the kit operations as written (the zero-ceiling guarantee). Statement position
    /// only; the parser keeps each written operation as an [`MsOp`] and `lower/ms.rs` emits it.
    Ms {
        ops: Vec<MsOp>,
        span: Span,
    },
    /// `require <cond>`: the condition's operations, inline, exactly as an `if` head writes them —
    /// a failing one ends the rest of the enclosing block (and, inside an [`Stmt::Attempt`] arm,
    /// that arm: the next `else_try` arm runs). Brought into the core together with
    /// [`Stmt::Attempt`] (SAL-B12 decision, see `lower/attempt.rs`): without it an attempt arm has
    /// no condition of its own and the first arm would always win.
    Require {
        cond: Expr,
        span: Span,
    },
    /// `attempt { … } else attempt { … } else { … }` (SAL-B12, G3a; the old front's §4.3 form):
    /// Native `try_begin` / `else_try` / `try_end`. Each block is one arm, tried in order; a final
    /// plain `else { … }` is one more arm. An arm ends early when an operation in it fails — in
    /// practice a [`Stmt::Require`] at its head (or in its middle, after earlier statements have
    /// already run: the ordering the `if` spelling cannot keep).
    Attempt {
        arms: Vec<Block>,
        span: Span,
    },
}

/// One raw Module System operation inside an `ms { … }` block, as written: the kit operation name
/// (`agent_set_speed_modifier`), its `neg|` / `this_or_next|` flags, and its arguments. The two written
/// shapes — the spec's tuple `(op, args…)` and the call-shaped `op(args…)` — parse to this same node.
#[derive(Debug, Clone, PartialEq)]
pub struct MsOp {
    /// The kit operation name (no flag prefixes; those are `neg` / `this_or_next`).
    pub name: String,
    pub neg: bool,
    pub this_or_next: bool,
    pub args: Vec<MsArg>,
    pub span: Span,
}

/// One argument of an [`MsOp`], in the shapes a raw operation takes. The parser classifies the literal
/// prefix spellings (`:local`, `$global`, `regN`, `sN`, `posN`) here, so the lowering never re-reads text;
/// everything name- or value-shaped stays an [`Expr`] and the lowering (G2 core) accepts only the raw
/// value forms there — a number, a percent, a colour, a bool, a literal-only text, or a path (a UW name,
/// resolved as the engine's value). Richer expressions are refused in `lower/ms.rs` (compute into a `let`
/// first); binding/warning for those is the H2 completion.
#[derive(Debug, Clone, PartialEq)]
pub enum MsArg {
    /// A UW expression: a number/percent/colour/bool/text literal or a path (see the type note above).
    Expr(Expr),
    /// `:name`: a Native local, verbatim (the name without the colon).
    Local(String),
    /// `$name`: a kit global variable, verbatim (the name without the dollar).
    Global(String),
    /// `regN` (N ≤ 255): a numeric register.
    Reg(u8),
    /// `sN`: a string register (`s60`), kept by its text like the rest of the lowering (`Arg::Name`).
    StrReg(String),
    /// `posN`: a position register (`pos61`), kept by its text (`Arg::Name`).
    PosReg(String),
}

/// What a `wait` waits for.
#[derive(Debug, Clone, PartialEq)]
pub enum Wait {
    /// `wait 2 seconds`, `wait 3 days`, `wait delay` (a constant duration).
    Time(Expr),
    /// `wait until c`: `c` is read again at every step until it holds.
    Until(Expr),
    /// `wait f(x)` (another flow, run to its end) or `wait quest_done(q) when q == 3` (an event; the names in
    /// the parentheses get its values). Which one it is the lowering decides from the name.
    On { call: Call, when: Option<Expr> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub callee: Path,
    pub args: Vec<Expr>,
    /// `f(x, mult = 2)`: the name written before argument `i` (`Some(mult)`), one entry per argument.
    pub names: Vec<Option<Ident>>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateUnit {
    Second,
    Minute,
    Hour,
}

/// The unit of a duration (`6 hours`, `0.5 seconds`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeUnit {
    Second,
    Minute,
    Hour,
    Day,
    Week,
}

/// Which clock a duration is measured on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Clock {
    /// Game time on the campaign map, counted in whole hours (`store_current_hours`).
    Game,
    /// Real time spent in missions (scenes), counted in milliseconds by the mission dispatcher.
    Mission,
}

impl TimeUnit {
    /// `second`/`seconds`, `minute`/`minutes`, … (both spellings).
    pub fn from_word(word: &str) -> Option<TimeUnit> {
        match word.strip_suffix('s').unwrap_or(word) {
            "second" => Some(TimeUnit::Second),
            "minute" => Some(TimeUnit::Minute),
            "hour" => Some(TimeUnit::Hour),
            "day" => Some(TimeUnit::Day),
            "week" => Some(TimeUnit::Week),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            TimeUnit::Second => "seconds",
            TimeUnit::Minute => "minutes",
            TimeUnit::Hour => "hours",
            TimeUnit::Day => "days",
            TimeUnit::Week => "weeks",
        }
    }

    /// Seconds and minutes are mission time; hours, days and weeks are game time.
    pub fn clock(self) -> Clock {
        match self {
            TimeUnit::Second | TimeUnit::Minute => Clock::Mission,
            TimeUnit::Hour | TimeUnit::Day | TimeUnit::Week => Clock::Game,
        }
    }

    /// Clock ticks in one of this unit: milliseconds (mission clock) or hours (game clock).
    pub fn ticks(self) -> i64 {
        match self {
            TimeUnit::Second => 1_000,
            TimeUnit::Minute => 60_000,
            TimeUnit::Hour => 1,
            TimeUnit::Day => 24,
            TimeUnit::Week => 168,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Add,
    Sub,
    Mul,
    Div,
    /// `%`: the remainder, on UW numbers as they are (`7.5 % 2` is 1.5).
    Rem,
    /// `&`, `|`, `^`, `<<`, `>>`: bit operations on whole numbers (a fraction is cut off first).
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    /// Integer or decimal, kept as thousandths (`0.5` → 500, `12` → 12000): UW numbers are fixed-point.
    Number {
        milli: i64,
        span: Span,
    },
    /// `150%` → 150.
    Percent {
        value: i64,
        span: Span,
    },
    /// `15 per second`: amount in thousandths per unit.
    Rate {
        milli: i64,
        unit: RateUnit,
        span: Span,
    },
    /// `6 hours`, `0.5 seconds`: amount in thousandths of the unit.
    Duration {
        milli: i64,
        unit: TimeUnit,
        span: Span,
    },
    /// `#3FA34D` → 0x3FA34D.
    Color {
        rgb: u32,
        span: Span,
    },
    /// String with `{expr}` parts kept as source text pieces: literal text and expressions alternate.
    Text {
        parts: Vec<TextPart>,
        span: Span,
    },
    Bool {
        value: bool,
        span: Span,
    },
    Tuple {
        items: Vec<Expr>,
        span: Span,
    },
    /// `{ field = <expr>, … }` (ROADMAP C5.4, U7): a sub-record written inside a `new` record's field
    /// (a mission template's `spawn_records = [ { entry = 0, … }, … ]`). It is a value only there: the
    /// record layer writes it as the kit layout's `{field value, …}` struct text, and no other part of
    /// the language computes with it (the checker never types a `new` body, the lowering never evaluates
    /// one). Fields keep the record body's spellings: `field = expr`, the older `field expr`, an optional
    /// `,` or `;` between fields, and values that are themselves records or lists.
    Record {
        fields: Vec<(Ident, Expr)>,
        span: Span,
    },
    Path(Path),
    Call(Call),
    /// `cells[i]`: one element of a list.
    Index {
        list: Path,
        index: Box<Expr>,
        span: Span,
    },
    Unary {
        neg: bool,
        not: bool,
        expr: Box<Expr>,
        span: Span,
    },
    Binary {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
        span: Span,
    },
    /// `count v in S where c`, `any …`, `all …`, `sum e for v in S where c`, `min …`, `max …` (DIL_V1 §4.5):
    /// one value folded over the same objects a `for v in S where c` visits. `value` is the `e` of
    /// `sum`/`min`/`max` (`None` for `count`/`any`/`all`); `iter` is what `for` takes (a range is a 2-tuple).
    Aggregate {
        kind: AggKind,
        value: Option<Box<Expr>>,
        var: Ident,
        iter: Box<Expr>,
        filter: Option<Box<Expr>>,
        span: Span,
    },
    /// `start f(x)` (DIL_V1 §11): runs the flow `f` alongside until its first `wait`; the value is its `flow` handle.
    Start {
        call: Call,
        span: Span,
    },
    /// `wait f(x)` as a value (`let x = wait f()`): what the flow `f` returned when it has run to its end.
    Wait {
        call: Call,
        span: Span,
    },
    /// `after <delay> { … }` as a value (D4k sugar, W7-9): the block runs once, that long from now,
    /// in a flow of its own; the value is its `flow` handle (`var NAME: flow` + `NAME = after … { }`,
    /// stopped with `NAME.cancel()`). The parser shoulders it only in the guarded shapes (a literal
    /// duration or one name for the delay, then the block); a statement `after … { … }` still
    /// parses as [`Stmt::After`].
    After {
        delay: Box<Expr>,
        body: Block,
        span: Span,
    },
}

/// Which fold an [`Expr::Aggregate`] makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AggKind {
    Count,
    Any,
    All,
    Sum,
    Min,
    Max,
}

impl AggKind {
    pub fn from_word(word: &str) -> Option<AggKind> {
        match word {
            "count" => Some(AggKind::Count),
            "any" => Some(AggKind::Any),
            "all" => Some(AggKind::All),
            "sum" => Some(AggKind::Sum),
            "min" => Some(AggKind::Min),
            "max" => Some(AggKind::Max),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            AggKind::Count => "count",
            AggKind::Any => "any",
            AggKind::All => "all",
            AggKind::Sum => "sum",
            AggKind::Min => "min",
            AggKind::Max => "max",
        }
    }

    /// `sum`/`min`/`max` fold a value (`sum e for v in S`); `count`/`any`/`all` only the objects.
    pub fn takes_value(self) -> bool {
        matches!(self, AggKind::Sum | AggKind::Min | AggKind::Max)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TextPart {
    Literal(String),
    Expr(Expr),
}

impl Expr {
    pub fn span(&self) -> Span {
        match self {
            Expr::Number { span, .. }
            | Expr::Percent { span, .. }
            | Expr::Rate { span, .. }
            | Expr::Duration { span, .. }
            | Expr::Color { span, .. }
            | Expr::Text { span, .. }
            | Expr::Bool { span, .. }
            | Expr::Tuple { span, .. }
            | Expr::Record { span, .. }
            | Expr::Index { span, .. }
            | Expr::Unary { span, .. }
            | Expr::Binary { span, .. }
            | Expr::Aggregate { span, .. }
            | Expr::Start { span, .. }
            | Expr::Wait { span, .. }
            | Expr::After { span, .. } => *span,
            Expr::Path(path) => path.span,
            Expr::Call(call) => call.span,
        }
    }
}
