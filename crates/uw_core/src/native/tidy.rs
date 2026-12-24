//! Several operations that read best as one line: `s4 = center.name` and the message that says `{s4}`, or a
//! value worked out in three steps.
//!
//! Such a line compiles to operations of the reader's own choosing (other registers, one step less), so the
//! writer keeps what Native has there ([`Exact`]). A record somebody changed gets Native's own operations back
//! for every line that still stands as it was written, and the reader's for the rest.

use std::collections::{HashMap, HashSet};

use super::read::is_temp;
use super::{Arg, Native, Op, REG0, REGISTERS};

/// A text register (`s4`), a number register (`reg4`) or a position register (`pos4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(into = "i64", from = "i64")]
pub enum Reg {
    Text(i64),
    Number(i64),
    Position(i64),
}

/// One number for each, as thousands of them are kept.
impl From<Reg> for i64 {
    fn from(reg: Reg) -> i64 {
        match reg {
            Reg::Text(n) => n * 3,
            Reg::Number(n) => n * 3 + 1,
            Reg::Position(n) => n * 3 + 2,
        }
    }
}

impl From<i64> for Reg {
    fn from(kept: i64) -> Reg {
        let n = kept.div_euclid(3);
        match kept.rem_euclid(3) {
            0 => Reg::Text(n),
            1 => Reg::Number(n),
            _ => Reg::Position(n),
        }
    }
}

/// Where the values of `{…}` go: registers no Native text of one line reaches for together with them.
pub(super) const FIRST_TEXT: i64 = 40;
pub(super) const FIRST_NUMBER: i64 = 52;

/// The operations Native has for lines and blocks of one record.
#[derive(Debug, Default, Clone)]
pub struct Exact {
    /// `None` when the record has the line twice, for different operations
    lines: HashMap<String, Option<Vec<Op>>>,
    /// by the block's lines: the block as it was written, and its operations
    blocks: HashMap<String, (String, Option<Vec<Op>>)>,
    /// what the text calls Native's registers: `{hero_name}` is `{s4}`
    pub names: HashMap<String, Reg>,
    /// those of `names` that one block of the record leaves for the others: they keep their register
    pub kept: HashSet<String>,
    /// text registers the block's own texts may not have: a script it calls has them ([`clashes`])
    pub avoid: HashSet<Reg>,
    /// what something reads after the blocks, by its number
    pub outside: HashSet<Reg>,
    /// what the scripts of the game do with registers; with it a changed text is looked through for two names
    /// that get into each other's way
    pub registers: Option<std::sync::Arc<Registers>>,
    /// the game's texts whose words stand in the code: `@You win.` -> `str_you_win`
    pub texts: HashMap<String, String>,
    /// every line of the game's own text: nobody is told what is wrong in one they did not write
    pub own: std::sync::Arc<HashSet<String>>,
}

impl Exact {
    /// The same record with nothing of the game's operations known, only which lines are its own.
    pub(super) fn bare(&self) -> Exact {
        Exact { avoid: self.avoid.clone(), own: self.own.clone(), ..Exact::default() }
    }

    pub fn add_line(&mut self, line: &str, ops: &[Op]) {
        let slot = self.lines.entry(line.trim().to_owned()).or_insert_with(|| Some(ops.to_vec()));
        if slot.as_deref() != Some(ops) {
            *slot = None;
        }
    }
    pub fn add_block(&mut self, text: &str, ops: &[Op]) {
        let slot = self.blocks.entry(trimmed(text)).or_insert_with(|| (text.to_owned(), Some(ops.to_vec())));
        if slot.1.as_deref() != Some(ops) {
            slot.1 = None;
        }
    }
    /// [`Exact::add_block`] for a text already known, with the operations it truly stands for.
    pub fn set_block(&mut self, text: &str, ops: &[Op]) {
        self.blocks.insert(trimmed(text), (text.to_owned(), Some(ops.to_vec())));
    }
    pub fn line(&self, line: &str) -> Option<&[Op]> {
        self.lines.get(line.trim())?.as_deref()
    }
    pub fn block(&self, text: &str) -> Option<&[Op]> {
        self.blocks.get(&trimmed(text))?.1.as_deref()
    }
    /// The lines of the game's blocks a text was made from: those it still has the half of.
    pub(super) fn made_from(&self, text: &str) -> HashSet<String> {
        fn lines(text: &str) -> HashSet<&str> {
            text.lines().map(str::trim).filter(|line| line.len() > 1).collect()
        }
        let here = lines(text);
        let of = |known: &HashSet<&str>| known.len() > 1 && known.iter().filter(|line| here.contains(*line)).count() * 2 >= known.len();
        self.blocks.values().map(|(text, _)| lines(text)).filter(of).flatten().map(str::to_owned).collect()
    }
    /// A text that stands for exactly `ops`.
    pub fn text_of(&self, ops: &[Op]) -> Option<&str> {
        self.blocks.values().filter(|(_, known)| known.as_deref().is_some_and(|known| super::first_difference(known, ops).is_none())).map(|(text, _)| text.as_str()).min()
    }
    /// The blocks that say `name`, as the game has them.
    pub(super) fn texts_with(&self, name: &str) -> impl Iterator<Item = &str> {
        self.blocks.values().map(|(text, _)| text.as_str()).filter(move |text| super::write::says(text, name))
    }
    /// The same without whole blocks: what a text with any change in it compiles to.
    pub fn lines_only(&self) -> Exact {
        Exact { blocks: HashMap::new(), ..self.clone() }
    }
    /// The same, for a block whose texts keep away from these registers.
    pub fn avoiding(&self, avoid: HashSet<Reg>) -> Exact {
        Exact { avoid, ..self.clone() }
    }
    /// What is left when the names in `moved` stand for something else.
    pub(super) fn without(&self, moved: &HashSet<String>) -> Exact {
        let mut out = self.lines_only();
        out.lines.retain(|line, _| !moved.iter().any(|name| super::write::says(line, name)));
        out
    }
    pub fn join(&mut self, other: Exact) {
        self.outside.extend(other.outside);
        self.texts.extend(other.texts);
        self.registers = self.registers.take().or(other.registers);
        self.names.extend(other.names);
        self.kept.extend(other.kept);
        if self.own.is_empty() {
            self.own = other.own;
        } else {
            std::sync::Arc::make_mut(&mut self.own).extend(other.own.iter().cloned());
        }
        for (line, ops) in other.lines {
            match ops {
                Some(ops) => self.add_line(&line, &ops),
                None => drop(self.lines.insert(line, None)),
            }
        }
        for (key, (text, ops)) in other.blocks {
            match ops {
                Some(ops) => self.add_block(&text, &ops),
                None => drop(self.blocks.insert(key, (text, None))),
            }
        }
    }
}

fn trimmed(text: &str) -> String {
    // in a `when { … }` a condition stands by itself; elsewhere `require` is before it
    let text = text.strip_prefix("when").filter(|rest| rest.starts_with(char::is_whitespace)).unwrap_or(text);
    text.lines().map(|line| line.trim()).map(|line| line.strip_prefix("require ").unwrap_or(line)).filter(|line| !line.is_empty()).collect::<Vec<_>>().join("\n")
}

/// Is what the reader made what the kit has? The reader's temporaries stand for the locals that carried
/// a value into one line.
pub(super) fn same(want: &[Op], got: &[Op]) -> bool {
    let mut temps: HashMap<&str, &str> = HashMap::new();
    want.len() == got.len()
        && want.iter().zip(got).all(|(a, b)| {
            a.code == b.code
                && a.args.len() == b.args.len()
                && a.args.iter().zip(&b.args).all(|(x, y)| match (x, y) {
                    (Arg::Str(x), Arg::Str(y)) if is_temp(y) => x.starts_with(':') && *temps.entry(y).or_insert(x) == x,
                    _ => x == y,
                })
        })
}

/// [`same`], for a line that puts several operations together: the registers a text is filled in from may be
/// others, and `x = a` then `x += b` is `x = a + b`.
pub(super) fn alike(native: &Native, want: &[Op], got: &[Op]) -> bool {
    same(&plain(native, want), &plain(native, got))
}

fn plain(native: &Native, ops: &[Op]) -> Vec<Op> {
    let mut ops = ops.to_vec();
    // `{!}` only keeps a text out of the language files
    for arg in ops.iter_mut().flat_map(|op| &mut op.args) {
        if let Arg::Str(text) = arg
            && text.starts_with("@{!}")
        {
            text.replace_range(1..4, "");
        }
    }
    // a text kept only for the operation that shows it
    if let [.., keeps, shows] = ops.as_slice()
        && let Some((Arg::Int(number), words)) = super::write::kept_text(native, keeps)
        && let Some(k) = super::write::text_taker(native, shows, *number)
    {
        let mut shows = shows.clone();
        shows.args[k] = words.clone();
        ops.truncate(ops.len() - 2);
        ops.push(shows);
    }
    if let Some(placed) = plain_place(native, &ops) {
        return placed;
    }
    if let Some(filled) = plain_fill(&ops) {
        return filled;
    }
    if let [first, second, ..] = ops.as_slice()
        && first.code == native.codes.assign
        && let ([dest, start], [changed, by]) = (first.args.as_slice(), second.args.as_slice())
        && dest == changed
        && let Some(name) = native.op_of(second.code).and_then(|op| op.name.strip_prefix("val_"))
        && let Some(store) = native.atlas.op(&format!("store_{name}")).filter(|_| matches!(name, "add" | "sub" | "mul" | "div" | "mod"))
    {
        let one = Op { code: store.code, args: vec![dest.clone(), start.clone(), by.clone()] };
        ops.splice(..2, [one]);
    }
    ops
}

/// `pos1.x = a`, `pos1.y = b` and the operation that takes `pos1`, whatever position register it was made in;
/// a new one (`init_position`) and an old one moved to `(a, b)` are the same for what takes only its x and y.
fn plain_place(native: &Native, ops: &[Op]) -> Option<Vec<Op>> {
    let code = |name: &str| native.atlas.op(name).map(|op| op.code);
    let (init, x, y, z) = (code("init_position")?, code("position_set_x")?, code("position_set_y")?, code("position_set_z")?);
    let start = usize::from(ops.first()?.code == init);
    let rest = &ops[start..];
    let place = rest.first()?.args.first()?.clone();
    if start == 1 && ops[0].args.as_slice() != [place.clone()] {
        return None;
    }
    let axes = rest.iter().take_while(|op| [x, y, z].contains(&op.code) && op.args.first() == Some(&place)).count();
    let in_order = rest.iter().zip([x, y, z]).take(axes).all(|(op, axis)| op.code == axis);
    if axes < 2 || rest.len() != axes + 1 || !in_order {
        return None;
    }
    let fresh = Arg::Int(super::read::FREE_POSITIONS[0]);
    let mut out = rest.to_vec();
    for op in &mut out[..axes] {
        op.args[0] = fresh.clone();
    }
    for arg in &mut out[axes].args {
        if *arg == place {
            *arg = fresh.clone();
        }
    }
    Some(out)
}

/// The registers of a text numbered in the order the text names them, and filled in that order.
fn plain_fill(ops: &[Op]) -> Option<Vec<Op>> {
    let (last, setters) = ops.split_last()?;
    if setters.is_empty() {
        return None;
    }
    let sets: Vec<Reg> = setters.iter().map(|op| op.args.first().and_then(register_of)).collect::<Option<_>>()?;
    let text = last.args.iter().find_map(|arg| match arg {
        Arg::Str(text) if text.starts_with('@') => Some(text),
        _ => None,
    })?;
    let mut order: Vec<Reg> = Vec::new();
    for reg in mentioned(text) {
        if sets.contains(&reg) && !order.contains(&reg) {
            order.push(reg);
        }
    }
    if order.len() != setters.len() {
        return None;
    }
    let fresh = |reg: Reg| {
        let at = order.iter().position(|known| *known == reg)? as i64;
        Some(match reg {
            Reg::Text(_) => Reg::Text(FIRST_TEXT + at),
            Reg::Number(_) => Reg::Number(FIRST_NUMBER + at),
            Reg::Position(_) => return None,
        })
    };
    let mut out = Vec::new();
    for reg in &order {
        let mut op = setters[sets.iter().position(|set| set == reg)?].clone();
        op.args[0] = match fresh(*reg)? {
            Reg::Text(n) | Reg::Position(n) => Arg::Int(n),
            Reg::Number(n) => Arg::Int(REG0 + n),
        };
        out.push(op);
    }
    let mut last = last.clone();
    for arg in &mut last.args {
        if let Arg::Str(text) = arg
            && text.starts_with('@')
        {
            *text = replace(text, |reg| fresh(reg).map(written));
        }
    }
    out.push(last);
    Some(out)
}

pub fn written(reg: Reg) -> String {
    match reg {
        Reg::Text(n) => format!("s{n}"),
        Reg::Number(n) => format!("reg{n}"),
        Reg::Position(n) => format!("pos{n}"),
    }
}

pub(super) fn register_of(arg: &Arg) -> Option<Reg> {
    match arg {
        Arg::Int(n) if (REG0..REG0 + REGISTERS).contains(n) => Some(Reg::Number(n - REG0)),
        Arg::Int(n) if (0..REGISTERS).contains(n) => Some(Reg::Text(*n)),
        _ => None,
    }
}

/// Is it a register the reader gives a name of the block's own?
fn is_handed_out(reg: Reg) -> bool {
    match reg {
        Reg::Text(n) => super::read::FREE_TEXTS.contains(&n),
        Reg::Position(n) => super::read::OWN_POSITIONS.contains(&n),
        Reg::Number(_) => false,
    }
}

/// Do `ops` use a register the reader hands out?
pub fn keeps_registers(native: &Native, ops: &[Op]) -> bool {
    let texts = ops.iter().flat_map(|op| &op.args).filter_map(|arg| match arg {
        Arg::Str(text) if text.starts_with('@') => Some(mentioned(text)),
        _ => None,
    });
    texts.flatten().chain(positions(native, ops)).any(is_handed_out)
}

/// A block's text registers, of those the reader hands out, that a script it calls overwrites before the block
/// reads them again. `changed` tells which blocks to look at.
pub fn clashes(native: &Native, blocks: &[Known], registers: &Registers, changed: &dyn Fn(usize) -> bool) -> Vec<(usize, HashSet<Reg>)> {
    let mut out = Vec::new();
    for (n, block) in blocks.iter().enumerate().filter(|(n, _)| changed(*n)) {
        let mut taken = HashSet::new();
        for (i, op) in block.ops.iter().enumerate() {
            let (true, Some(Arg::Str(script))) = (op.code == native.codes.call_script, op.args.first()) else { continue };
            let mut touched = registers.touches(script);
            // a register whose number is worked out is one of the kit's
            if registers.any_position(script) {
                touched.retain(|reg| !matches!(reg, Reg::Position(_)));
            }
            let mut read = registers.reads_first(native, &block.ops[i + 1..]);
            read.extend(outer_loop(native, &block.ops[..i]).map(|start| registers.reads_first(native, &block.ops[start + 1..i])).unwrap_or_default());
            taken.extend(read.into_iter().filter(|reg| touched.contains(reg) && is_handed_out(*reg)));
        }
        if !taken.is_empty() {
            out.push((n, taken));
        }
    }
    out
}

/// The outermost loop still open after `ops`.
fn outer_loop(native: &Native, ops: &[Op]) -> Option<usize> {
    let mut open: Vec<Option<usize>> = Vec::new();
    for (i, op) in ops.iter().enumerate() {
        if op.code == native.codes.try_end {
            open.pop();
        } else if op.code == native.codes.try_begin {
            open.push(None);
        } else if native.op_of(op.code).is_some_and(|info| info.name.starts_with("try_for_")) {
            open.push(Some(i));
        }
    }
    open.into_iter().flatten().next()
}

pub(super) fn every_position() -> impl Iterator<Item = Reg> {
    (0..REGISTERS).map(Reg::Position)
}

/// Does the operation give its first operand, a position, a wholly new value?
pub(super) fn makes_position(name: &str) -> bool {
    matches!(name, "init_position" | "copy_position")
        || name.starts_with("position_transform_position_")
        || name.contains("get_") && (name.ends_with("_position") || name.ends_with("_position_around_position"))
}

/// `position_set_x` sets axis 1, and so on.
pub(super) fn axis_set(name: &str) -> Option<i64> {
    match name {
        "position_set_x" => Some(1),
        "position_set_y" => Some(2),
        "position_set_z" => Some(3),
        _ => None,
    }
}

/// One axis of a position, for [`Registers::reads_first`]: no register has such a number.
fn axis_of(position: i64, axis: i64) -> Reg {
    Reg::Position(position + axis * 1000)
}

/// The position registers `ops` hands to operations that take a position.
pub fn positions(native: &Native, ops: &[Op]) -> HashSet<Reg> {
    let mut out = HashSet::new();
    for op in ops {
        for (n, arg) in op.args.iter().enumerate() {
            if let Arg::Int(k) = arg
                && (0..REGISTERS).contains(k)
                && native.takes_position(op.code, n)
            {
                out.insert(Reg::Position(*k));
            }
        }
    }
    out
}

/// The register `{s4}`, `{reg5}`, `{reg5?a:b}` names: what stands between the braces, and what follows the name.
fn named(inside: &str) -> Option<(Reg, &str)> {
    let end = inside.find('?').unwrap_or(inside.len());
    let (name, rest) = inside.split_at(end);
    let reg = match super::register(name)? {
        (super::Register::Reg, n) => Reg::Number(n),
        (super::Register::Text, n) if rest.is_empty() => Reg::Text(n),
        _ => return None,
    };
    Some((reg, rest))
}

/// `text` with the registers it fills in written as `with` says.
pub fn replace(text: &str, with: impl Fn(Reg) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..=open]);
        rest = &rest[open + 1..];
        // `{reg3?you devise:{s3} devises}`: the choice may hold more braces, the name ends at its `?`
        let end = rest.find(['{', '}', '?']).unwrap_or(rest.len());
        if rest[end..].starts_with(['}', '?'])
            && let Some((reg, _)) = named(&rest[..rest.len().min(end + usize::from(rest[end..].starts_with('?')))])
            && let Some(new) = with(reg)
        {
            out.push_str(&new);
            rest = &rest[end..];
        }
    }
    out.push_str(rest);
    out
}

/// The registers a text fills in, in order.
pub fn mentioned(text: &str) -> Vec<Reg> {
    let out = std::cell::RefCell::new(Vec::new());
    replace(text, |reg| {
        out.borrow_mut().push(reg);
        None
    });
    out.into_inner()
}

/// The order of `ops` with every register a text fills in fetched right before that text, where nothing in
/// between can tell: conditions and values that have nothing to do with it.
pub(super) fn gathered(native: &Native, ops: &[Op], registers: &Registers, outside: &HashSet<Reg>) -> Vec<usize> {
    let mut order: Vec<usize> = (0..ops.len()).collect();
    for user in 0..ops.len() {
        let mut wanted: Vec<Reg> = Vec::new();
        for arg in &ops[user].args {
            if let Arg::Str(text) = arg
                && let Some(text) = text.strip_prefix('@')
            {
                wanted.extend(mentioned(text).into_iter().filter(|reg| !wanted.contains(reg)).collect::<HashSet<_>>());
            }
        }
        if wanted.is_empty() {
            continue;
        }
        let later = registers.reads_first(native, &ops[user + 1..]);
        wanted.retain(|reg| !later.contains(reg) && !outside.contains(reg));
        let at = order.iter().position(|i| *i == user).expect("every operation has a place");
        let mut target = at;
        for place in (0..at).rev() {
            let op = &ops[order[place]];
            let Some(info) = native.op_of(op.code) else { break };
            let sets = op.args.first().and_then(register_of).filter(|reg| match reg {
                Reg::Text(_) => info.name.starts_with("str_store_"),
                Reg::Number(_) => info.lhs && !info.name.starts_with("val_"),
                Reg::Position(_) => false,
            });
            if let Some(reg) = sets.filter(|reg| wanted.contains(reg)) {
                wanted.retain(|other| *other != reg);
                if order[place + 1..target].iter().all(|i| passes(native, op, reg, &ops[*i])) {
                    let moved = order.remove(place);
                    target -= 1;
                    order.insert(target, moved);
                }
            }
            let name = info.name.as_str();
            if name.starts_with("try_") || name.starts_with("else_try") || wanted.is_empty() {
                break;
            }
        }
    }
    order
}

/// May `setter`, which fills `reg`, run after `op` instead of before it?
fn passes(native: &Native, setter: &Op, reg: Reg, op: &Op) -> bool {
    let Some(info) = native.op_of(op.code) else { return false };
    let name = info.name.as_str();
    let value = info.lhs && (["assign", "store_", "val_", "str_store_"].iter().any(|head| name.starts_with(head)) || name.contains("_get_"));
    let text = name.starts_with("str_store_");
    let condition = info.can_fail && !info.lhs && op.code != native.codes.call_script && !name.contains("str");
    if !(value || text || condition) || name.starts_with("try_") || name.starts_with("store_script_param") {
        return false;
    }
    let touches = op.args.iter().any(|arg| match arg {
        Arg::Str(text) if text.starts_with('@') => mentioned(text).contains(&reg),
        Arg::Str(text) if text.starts_with([':', '$']) => false,
        Arg::Str(thing) => native.texts_of(thing).iter().any(|text| mentioned(text).contains(&reg)),
        arg => register_of(arg) == Some(reg),
    });
    // a value the setter works with must not change before it runs
    let changes = (value || text) && op.args.first().is_some_and(|place| setter.args[1..].contains(place));
    !touches && !changes
}

/// Which registers Native's blocks count on.
#[derive(Debug, Default)]
#[cfg_attr(test, derive(PartialEq))]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Registers {
    /// script -> what it reads that it did not set itself
    needs: HashMap<String, HashSet<Reg>>,
    /// script -> what a caller reads after calling it
    after: HashMap<String, HashSet<Reg>>,
    /// script -> what it, or a script it calls, gives another value
    touches: HashMap<String, HashSet<Reg>>,
}

/// A block of the game, for [`Registers::new`].
pub struct Known {
    /// the script it is the body of
    pub script: Option<String>,
    pub ops: Vec<Op>,
    /// what the record's own texts, shown after it, fill in
    pub shown: HashSet<Reg>,
    /// the blocks of one record have the same one: a script a block calls may leave a position for the next
    pub record: usize,
}

/// Which scripts have to be looked at again: only those that name one of which something new is known.
struct News<'b> {
    /// `script_x` -> the blocks that name it
    named: HashMap<&'b str, Vec<usize>>,
    waits: Vec<bool>,
}

impl<'b> News<'b> {
    fn of(blocks: &'b [Known]) -> Self {
        let mut named: HashMap<&str, Vec<usize>> = HashMap::new();
        for (n, block) in blocks.iter().enumerate().filter(|(_, block)| block.script.is_some()) {
            for arg in block.ops.iter().flat_map(|op| &op.args) {
                if let Arg::Str(text) = arg
                    && let Some(script) = text.strip_prefix("script_")
                {
                    named.entry(script).or_default().push(n);
                }
            }
        }
        News { named, waits: vec![true; blocks.len()] }
    }

    /// Whether block `n` is to be looked at, which it then is.
    fn waits(&mut self, n: usize) -> bool {
        std::mem::take(&mut self.waits[n])
    }

    /// Something new is known of `script`.
    fn tell(&mut self, script: &str) {
        for n in self.named.get(script).into_iter().flatten() {
            self.waits[*n] = true;
        }
    }
}

impl Registers {
    pub fn new(native: &Native, blocks: &[Known]) -> Registers {
        Registers::learn(native, blocks, false)
    }

    /// `every`: looks at every script each time round, not only where something new is known. It learns the same.
    fn learn(native: &Native, blocks: &[Known], every: bool) -> Registers {
        let mut out = Registers::default();
        let mut news = News::of(blocks);
        loop {
            let mut grown = false;
            for (n, block) in blocks.iter().enumerate() {
                let Some(script) = &block.script else { continue };
                if !news.waits(n) && !every {
                    continue;
                }
                let new = !out.needs.contains_key(&format!("script_{script}"));
                let needs = out.reads_first(native, &block.ops);
                let known = out.needs.entry(format!("script_{script}")).or_default();
                let more = needs.iter().any(|reg| !known.contains(reg));
                known.extend(needs);
                grown |= more;
                // the first time is news too: until then a call of it says what its texts say
                if more || new {
                    news.tell(script);
                }
            }
            if !grown {
                break;
            }
        }
        let mut news = News::of(blocks);
        loop {
            let mut grown = false;
            for (n, block) in blocks.iter().enumerate() {
                let Some(script) = &block.script else { continue };
                if !news.waits(n) && !every {
                    continue;
                }
                let mut own = out.given(native, &block.ops);
                let known = out.touches.entry(format!("script_{script}")).or_default();
                own.retain(|reg| !known.contains(reg));
                if !own.is_empty() {
                    grown = true;
                    news.tell(script);
                }
                known.extend(own);
            }
            if !grown {
                break;
            }
        }
        let mut by_record: HashMap<usize, Vec<(usize, HashSet<Reg>)>> = HashMap::new();
        for (n, block) in blocks.iter().enumerate().filter(|(_, block)| block.script.is_none()) {
            let mut reads = out.reads_first(native, &block.ops);
            reads.retain(|reg| matches!(reg, Reg::Position(_)));
            by_record.entry(block.record).or_default().push((n, reads));
        }
        // the engine may read what its own scripts leave
        for script in blocks.iter().filter_map(|block| block.script.as_ref()).filter(|script| script.starts_with("game_")) {
            out.after.insert(format!("script_{script}"), every_position().collect());
        }
        // a script's callers, and what they read once it is done
        let mut calls: Vec<(String, Option<String>)> = Vec::new();
        for (n, block) in blocks.iter().enumerate() {
            let next: HashSet<Reg> = match block.script {
                Some(_) => HashSet::new(),
                None => by_record.get(&block.record).into_iter().flatten().filter(|(other, _)| *other != n).flat_map(|(_, reads)| reads.iter().copied()).collect(),
            };
            let caller = block.script.as_ref().map(|script| format!("script_{script}"));
            for (i, op) in block.ops.iter().enumerate() {
                if let (true, Some(Arg::Str(script))) = (op.code == native.codes.call_script, op.args.first()) {
                    let reads = out.reads_first(native, &block.ops[i + 1..]);
                    // the loop it stands in comes round again
                    let again = outer_loop(native, &block.ops[..i]).map(|start| out.reads_first(native, &block.ops[start + 1..i])).unwrap_or_default();
                    let after = out.after.entry(script.clone()).or_default();
                    after.extend(reads);
                    after.extend(again.into_iter().filter(|reg| matches!(reg, Reg::Position(_))));
                    after.extend(&next);
                    after.extend(&block.shown);
                    calls.push((script.clone(), caller.clone()));
                }
            }
        }
        loop {
            let mut grown = false;
            for (script, caller) in &calls {
                let Some(more) = caller.as_ref().and_then(|caller| out.after.get(caller)).cloned() else { continue };
                let after = out.after.entry(script.clone()).or_default();
                let had = after.len();
                after.extend(more);
                grown |= after.len() > had;
            }
            if !grown {
                return out;
            }
        }
    }

    /// What `ops`, with the scripts they call, give another value.
    pub fn given(&self, native: &Native, ops: &[Op]) -> HashSet<Reg> {
        let mut out = positions(native, ops);
        if native.any_position(ops) {
            out.extend(every_position());
        }
        for op in ops {
            let Some(info) = native.op_of(op.code) else { continue };
            if op.code == native.codes.call_script {
                out.extend(op.args.first().into_iter().flat_map(|script| if let Arg::Str(script) = script { self.touches(script) } else { HashSet::new() }));
            } else if info.name.starts_with("str_store_") {
                out.extend(op.args.first().and_then(register_of));
            } else if info.lhs {
                out.extend(op.args.first().and_then(register_of).filter(|reg| matches!(reg, Reg::Number(_))));
            }
        }
        out
    }

    /// Is it one of the game's own scripts, looked at when this was learned?
    pub(super) fn knows(&self, script: &str) -> bool {
        self.needs.contains_key(script)
    }

    /// What `script_x` and the scripts it calls give another value.
    pub fn touches(&self, script: &str) -> HashSet<Reg> {
        self.touches.get(script).cloned().unwrap_or_default()
    }

    /// May `script_x` use whatever position register it is told to?
    pub(super) fn any_position(&self, script: &str) -> bool {
        self.touches.get(script).is_some_and(|touches| every_position().all(|reg| touches.contains(&reg)))
    }

    /// What `script_x` reads that its caller set.
    pub(super) fn needs(&self, script: &str) -> HashSet<Reg> {
        self.needs.get(script).cloned().unwrap_or_default()
    }

    /// What the callers of a script read once it is done.
    pub fn after(&self, script: &str) -> HashSet<Reg> {
        self.after.get(&format!("script_{script}")).cloned().unwrap_or_default()
    }

    /// The registers `ops` reads before it surely sets them.
    pub fn reads_first(&self, native: &Native, ops: &[Op]) -> HashSet<Reg> {
        /// A `try` or loop being read: what was set before it, what each arm set, and whether its last arm may
        /// be left out.
        struct Open {
            before: HashSet<Reg>,
            arms: Vec<HashSet<Reg>>,
            asks: bool,
        }
        let (mut reads, mut set): (HashSet<Reg>, HashSet<Reg>) = Default::default();
        let mut open: Vec<Open> = Vec::new();
        // `ops` may begin inside an arm: the arms after it are not for this way through
        let mut passing = false;
        for op in ops {
            let Some(info) = native.op_of(op.code) else { continue };
            if op.code == native.codes.try_begin || info.name.starts_with("try_for_") {
                open.push(Open { before: set.clone(), arms: Vec::new(), asks: op.code != native.codes.try_begin });
            } else if op.code == native.codes.try_end {
                match open.pop() {
                    Some(Open { before, mut arms, asks }) => {
                        arms.push(std::mem::take(&mut set));
                        set = if asks { before } else { arms.into_iter().reduce(|a, b| &a & &b).unwrap_or_default() };
                    }
                    None => passing = false,
                }
            } else if op.code == native.codes.else_try {
                match open.last_mut() {
                    Some(last) => {
                        let before = last.before.clone();
                        last.arms.push(std::mem::replace(&mut set, before));
                        last.asks = false;
                    }
                    None => passing = true,
                }
            } else if info.can_fail && !info.lhs
                && let Some(last) = open.last_mut()
            {
                last.asks = true;
            }
            if passing {
                continue;
            }
            let position = |arg: &Arg| matches!(arg, Arg::Int(k) if (0..REGISTERS).contains(k));
            for (n, arg) in op.args.iter().enumerate().filter(|(n, _)| native.takes_position(op.code, *n)) {
                let Arg::Int(k) = arg else {
                    reads.extend(every_position().filter(|reg| !set.contains(reg)));
                    continue;
                };
                if !position(arg) || n == 0 && (makes_position(&info.name) || axis_set(&info.name).is_some()) {
                    continue;
                }
                let axes: &[i64] = match info.name.as_str() {
                    "position_get_x" => &[1],
                    "position_get_y" => &[2],
                    name if super::write::PLACED.contains(&name) => &[1, 2],
                    _ => &[],
                };
                let known = set.contains(&Reg::Position(*k)) || !axes.is_empty() && axes.iter().all(|axis| set.contains(&axis_of(*k, *axis)));
                if !known {
                    reads.insert(Reg::Position(*k));
                }
            }
            let sets_first = native.gives_text(op.code) || info.lhs && !info.name.starts_with("val_");
            for (n, arg) in op.args.iter().enumerate() {
                let mut read = |reg: Reg| {
                    if !set.contains(&reg) {
                        reads.insert(reg);
                    }
                };
                match arg {
                    Arg::Str(text) if text.starts_with('@') => mentioned(text).into_iter().for_each(&mut read),
                    Arg::Str(text) if text.starts_with([':', '$']) => {}
                    Arg::Str(text) => match self.needs.get(text) {
                        Some(needs) => needs.iter().copied().for_each(&mut read),
                        None => native.texts_of(text).iter().flat_map(|text| mentioned(text)).for_each(&mut read),
                    },
                    Arg::Int(_) if n == 0 && sets_first => {}
                    arg => match register_of(arg) {
                        Some(reg @ Reg::Number(_)) => read(reg),
                        Some(reg) if native.takes_text(op.code, n) => read(reg),
                        _ => {}
                    },
                }
            }
            if sets_first {
                set.extend(op.args.first().and_then(register_of));
            }
            if let Some(Arg::Int(k)) = op.args.first().filter(|arg| position(arg)) {
                if makes_position(&info.name) {
                    set.extend([Reg::Position(*k), axis_of(*k, 1), axis_of(*k, 2)]);
                } else if let Some(axis) = axis_set(&info.name) {
                    set.insert(axis_of(*k, axis));
                }
            }
        }
        reads
    }
}

impl Native<'_> {
    /// Does operand `n` (from 0) of the operation take a position register, by the name the kit gives it?
    pub(super) fn takes_position(&self, code: u64, n: usize) -> bool {
        self.takes(code, n).map_or_else(|| self.is_position(code, n), |takes| takes.0)
    }

    /// Does operand `n` (from 0) take a text, or the number of a text register?
    pub(super) fn takes_text(&self, code: u64, n: usize) -> bool {
        self.takes(code, n).map_or_else(|| self.is_text(code, n), |takes| takes.1)
    }

    /// Both answers, from what was worked out once for every operation of the kit: this is asked millions of times.
    fn takes(&self, code: u64, n: usize) -> Option<(bool, bool)> {
        let known = self.takes.get_or_init(|| {
            let bits = |code: u64, is: &dyn Fn(u64, usize) -> bool| (0..u32::BITS).filter(|n| is(code, *n as usize)).fold(0, |all, n| all | 1 << n);
            let codes = self.atlas.ops.iter().map(|op| op.code & !(self.codes.neg | self.codes.next));
            codes.map(|code| (code, (bits(code, &|code, n| self.is_position(code, n)), bits(code, &|code, n| self.is_text(code, n))))).collect()
        });
        let (positions, texts) = known.get(&(code & !(self.codes.neg | self.codes.next))).filter(|_| n < 32)?;
        Some((positions >> n & 1 == 1, texts >> n & 1 == 1))
    }

    fn is_position(&self, code: u64, n: usize) -> bool {
        let param = self.param_of(code, n);
        // `position_x` and the age slider are numbers
        param.is_some_and(|param| param.contains("pos") && !["_x", "_y", "_min", "_max", "slider_pos"].iter().any(|tail| param.ends_with(tail)))
    }

    fn is_text(&self, code: u64, n: usize) -> bool {
        let named = self.op_of(code).is_some_and(|info| info.name.contains("str_") || info.name.contains("string"));
        named || self.param_of(code, n).is_some_and(|param| param.starts_with("string") || param.ends_with("string_id") || param.ends_with("string_no") || param.ends_with("g_register"))
    }

    /// Does the operation fill the text register it is given first?
    pub(super) fn gives_text(&self, code: u64) -> bool {
        self.op_of(code).is_some_and(|info| info.name.starts_with("str_store_") || info.name == "game_key_get_mapped_key_name")
    }

    fn param_of(&self, code: u64, n: usize) -> Option<&str> {
        let info = self.op_of(code)?;
        match self.words.params.get(&info.name) {
            Some(params) => params.get(n).map(String::as_str),
            None => info.signature.split('<').skip(1).nth(n).and_then(|part| part.split('>').next()),
        }
    }

    /// Do `ops` use a position register whose number is worked out?
    pub(super) fn any_position(&self, ops: &[Op]) -> bool {
        ops.iter().any(|op| op.args.iter().enumerate().any(|(n, arg)| matches!(arg, Arg::Str(_)) && self.takes_position(op.code, n)))
    }

    /// Every text with a `{…}` a thing of the game carries (a string, a menu's text).
    pub(super) fn texts_of(&self, reference: &str) -> Vec<String> {
        fn walk(value: &serde_json::Value, out: &mut Vec<String>) {
            match value {
                serde_json::Value::String(text) if text.contains('{') => out.push(text.clone()),
                serde_json::Value::Array(items) => items.iter().for_each(|item| walk(item, out)),
                serde_json::Value::Object(map) => map.values().for_each(|item| walk(item, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        if let Some((_, entry)) = self.atlas.resolve_ref(reference) {
            walk(&entry.value, &mut out);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn atlas() -> uw_atlas::Atlas {
        uw_atlas::Atlas::from_path(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_kit.json")).expect("the kit fixture loads")
    }

    #[test]
    fn what_an_operand_takes_is_remembered_as_it_was_worked_out() {
        let atlas = atlas();
        let native = Native::new(&atlas).unwrap();
        for op in &atlas.ops {
            for code in [op.code, op.code | native.codes.neg, op.code | native.codes.next] {
                for n in 0..40 {
                    assert_eq!((native.takes_position(code, n), native.takes_text(code, n)), (native.is_position(code, n), native.is_text(code, n)), "{} {n}", op.name);
                }
            }
        }
    }

    /// Scripts that call each other in every order, themselves too, and blocks that call them.
    #[test]
    fn looking_only_where_something_is_new_learns_the_same() {
        let atlas = atlas();
        let native = Native::new(&atlas).unwrap();
        let code = |name: &str| atlas.op(name).unwrap_or_else(|| panic!("the fixture has {name}")).code;
        let (call, assign, store, message, begin, end) =
            (code("call_script"), code("assign"), code("str_store_string"), code("display_message"), code("try_begin"), code("try_end"));
        let mut dice = 0x9e37_79b9_7f4a_7c15_u64;
        let mut roll = move |sides: u64| {
            dice ^= dice << 13;
            dice ^= dice >> 7;
            dice ^= dice << 17;
            (dice >> 20) % sides
        };
        let mut learned = 0;
        for _ in 0..40 {
            let many = 30;
            let blocks: Vec<Known> = (0..many + 10)
                .map(|n| {
                    let mut ops = Vec::new();
                    for _ in 0..1 + roll(8) {
                        let reg = Arg::Int((1 << 56) + roll(12) as i64);
                        let script = Arg::Str(format!("script_s{}", roll(many)));
                        let (code, args) = match roll(7) {
                            0..=2 => (call, vec![script]),
                            3 => (assign, vec![reg, Arg::Int(1)]),
                            4 => (assign, vec![Arg::Str(":x".to_owned()), reg]),
                            5 => (store, vec![Arg::Int(roll(9) as i64), Arg::Str(format!("@{{s{}}}", roll(9)))]),
                            _ => (message, vec![Arg::Str(format!("@{{reg{}}} {{s{}}}", roll(12), roll(9)))]),
                        };
                        let inside = roll(4) == 0;
                        ops.extend(inside.then(|| Op { code: begin, args: Vec::new() }));
                        ops.push(Op { code, args });
                        ops.extend(inside.then(|| Op { code: end, args: Vec::new() }));
                    }
                    // two scripts of one name are one
                    Known { script: (n < many).then(|| format!("s{}", n - u64::from(n % 11 == 5))), ops, shown: HashSet::new(), record: n as usize / 2 }
                })
                .collect();
            let known = Registers::new(&native, &blocks);
            assert_eq!(known, Registers::learn(&native, &blocks, true));
            learned += known.needs.values().chain(known.touches.values()).map(HashSet::len).sum::<usize>();
        }
        assert!(learned > 1000, "{learned}");
    }
}
