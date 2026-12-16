//! H1 (ROADMAP §H, plan §6 SAL-C01): the remaining Native operations — everything the kit-word view
//! still leaves in the kit's form once the F families are accounted for.
//!
//! ## Enumeration first (base `6db0324`, real atlas, `uw view` measure)
//!
//! `Viewer::line` writes 12038/85308 operations (14.1%); 73270 instances over 520 distinct operation
//! names stay in the kit form. Split by the lane that owns the family:
//!
//! | family (owner lane) | distinct ops | instances |
//! |---|---:|---:|
//! | flow/condition core — `try_begin/else_try/try_end`, `eq/gt/ge/is_between` (SAL-B01, F3) | 7 | 30348 |
//! | assign/arithmetic/`store_*` (SAL-B02, F4) | 60 | 19422 |
//! | slots `*_get_slot/*_set_slot/*_slot_eq…` (SAL-B04, F6) | 39 | 5498 |
//! | text/position `str_store_*`, `position_*`, `*_get_position` (SAL-B06, F8) | 59 | 4934 |
//! | `call_script` (SAL-B03, F5) | 1 | 3642 |
//! | loops `try_for_*` (SAL-B05, F7) | 4 | 1570 |
//! | **remainder — this lane (H1)** | **350** | **7856** |
//!
//! The remainder is not a family of its own: it is kit words whose *operands* the old `Viewer::arg`
//! cannot write (a Native global, a numeric register, a register written by its kit name — `reg0`,
//! `s5`, `pos3` — in the `.txt` files), kit words the first-candidate-wins table hides behind a
//! shorter sibling (a trailing optional parameter given in Native), plain getter words that are
//! only ever read as a value (`agent_get_team` → `a.team`), and condition words with such operands.
//! Why `Viewer::line` returns `None` for the 7856 remainder instances (measured per instance over
//! the real atlas; first matching reason):
//!
//! | reason | instances | H1 closes |
//! |---|---:|---|
//! | getter-only word (no run/set word) | 3149 | the single-step, writable-place subset (below) |
//! | `condition_written_in_block` (line `None`, block writes it) | 1565 | already written as a condition |
//! | a `Arg::Global` operand | 1415 | 1411 via `global.<name>` operands |
//! | `neg`/`this_or_next` statement | 547 | conditions only, by design |
//! | more arguments than the first template (optional given) | 428 | 404 via exact-arity sibling / appended call arguments |
//! | fewer arguments than the first template | 304 | the exact-arity sibling subset |
//! | text operand with `{` or `"` | 252 | quote-only texts; `{` stays F8's |
//! | condition-only word as a statement | 102 | 55 condition instances via extended operands |
//! | object-kind mismatch / other | 54 | no (see K-items in the lane report) |
//! | no kit word at all | 30 | no — the `kit_ops()` gaps (SAL-B07/F9) |
//! | unresolvable name operand | 10 | no |
//!
//! Measured with this module wired as the fallback over the same corpus: 3244 of the 7856
//! remainder instances gain a line (199 distinct operations gain at least one; 151 distinct
//! operations gain none), and 55 of the 401 remainder condition instances the old `condition`
//! leaves gain one. Register-name operands (`pos1` as a value) are not a *coverage* reason —
//! the old arg renders them through the constant alias table (`pos1` → `pierce`) — they are a
//! correctness fix here.
//!
//! ## What this module writes (the generic fallback, no new words)
//!
//! - [`H1Viewer::arg`]: `Viewer::arg` spelled wider — `$g_x` → `global.g_x`, register `n` → `reg{n}`,
//!   a register name (`reg0`/`s5`/`pos3`) stands as the kit writes it, a quick string containing `"`
//!   (but no `{` and no `\`) is escaped. A register name wins over the easy-constant table: the
//!   committed constants alias `pos1`/`s0` to the damage names `pierce`/`cut` (same header values),
//!   so the old order prints a position register as a damage type.
//! - [`H1Viewer::line`]: every run/set kit word for the operation, not only the first — an exact
//!   arity match wins; for a run (call) word the trailing Native arguments past the template are
//!   written as further call arguments (the optional-parameter spellings `kit_properties` generates
//!   as sibling properties). Failing that, a single-step getter word reads as one assignment:
//!   `(agent_get_team, reg0, :a)` → `reg0 = a.team`, `(get_player_agent_no, :a)` →
//!   `a = game.player_agent_no`. The destination must be a writable place (local, `global.<name>`,
//!   register); anything else stays unwritten.
//! - [`H1Viewer::condition`]: the comparisons, negations included (`lt/le/neq`, negated
//!   `is_between` → `not (…)`), and the kit condition words, all over the extended operands.
//!   (The comparison table overlaps SAL-B01's `view_f3`; the integrator may drop this copy and
//!   call `view_f3::condition_part` on [`H1Viewer::arg`] output instead.)
//!
//! Sibling-owned families are excluded by operation name ([`sibling_owned`], private): F4's
//! arithmetic ops, `call_script*`, slot accesses and slot conditions, `try_for_*`, and the
//! `str_*`/`position_*`/`*_get_position` families. Their generated easy words (`value.assign`,
//! `math.add`, `call.script`, `troop.slot`) spell differently from the lanes' forms, so H1 never
//! competes with them. (H1's condition comparisons overlap F3's table the same way; see above.)
//!
//! Deliberately still `None` (the kit form stays, nothing is hidden): a global or register in the
//! *object* seat of a kit word (`jump_to_menu $g_x`, `check_quest_active $g_quest`) — the object's
//! kind prefix is what the lowering matches on, and `global.g_x.jump()` does not read back today;
//! a negated/`this_or_next` statement; a text with `{` (interpolation is F8's escape problem) or
//! with `\`; a getter needing several operations, a plain-path getter with further arguments, or a
//! getter into a string/position register (those values are F8's text/position expressions); an
//! operation no kit word names at all (the `kit_ops()` gaps are SAL-B07/F9's list).
//!
//! ## Integrator wiring (this file touches neither `view.rs` nor `lib.rs`)
//!
//! 1. `lib.rs`: `pub mod view_h1;`
//! 2. `view.rs::Viewer::arg`: return `H1Viewer::arg` results where the old body returns `None`
//!    (global/register/register-name operands — this alone lifts every F family's lines too).
//! 3. `view.rs::Viewer::line`: after the current body gives `None`, try `H1Viewer::line`
//!    (hold one `H1Viewer` beside the maps, or build it in `Viewer::new`).
//! 4. `view.rs::Viewer::condition`: same fallback with `H1Viewer::condition`.
//! 5. Block rendering: getter lines are plain `d = …`; folding the first local write to `let d = …`
//!    is block state (F4's `Scope` owns it for arithmetic — share one declared-set).
//! 6. `uw_cli::view::measure`: count the H1 fallback as written, or the measure will not move.

use std::collections::HashMap;

use uw_atlas::Atlas;

use crate::lower::kit::{kit_constant_names, kit_ops, kit_properties};
use crate::lower::singular;
use crate::{Arg, Op};

/// One run/set kit word: the path pattern, its argument template, kind.
#[derive(Debug, Clone, PartialEq)]
struct Word {
    path: String,
    args: Vec<String>,
    set: bool,
}

/// One single-step getter word (`prop.get` of length 1): path pattern and argument template.
#[derive(Debug, Clone, PartialEq)]
struct GetWord {
    path: String,
    args: Vec<String>,
}

/// One single-step condition word (`prop.cond` of length 1): path pattern and argument template.
#[derive(Debug, Clone, PartialEq)]
struct CondWord {
    path: String,
    args: Vec<String>,
}

/// The H1 remainder viewer: every kit word by Native operation (not only the first), the easy
/// constant names, ready to write the operations `Viewer` leaves.
pub struct H1Viewer {
    /// Native operation → every run/set word that writes it, in generation order.
    run_set: HashMap<String, Vec<Word>>,
    /// Native operation → every single-step getter word that reads it.
    get: HashMap<String, Vec<GetWord>>,
    /// Native condition → every single-step condition word that tests it.
    cond: HashMap<String, Vec<CondWord>>,
    /// Native constant → its easy name (`ca_strength` → `ca.strength`).
    constants: HashMap<String, String>,
    /// Role-split `word` → `Some(subject)` maps when only one subject carries that word
    /// with `{object}` in that role (`set`, `run`, `get`, `cond`).
    unique_subjects: UniqueSubjects,
}

impl Default for H1Viewer {
    fn default() -> H1Viewer {
        H1Viewer::new()
    }
}

/// True for a Native register written by its kit name: `reg<n>`, `pos<n>` or `s<n>` (1–3 digits).
/// These are the tokens the `.txt` files carry where the lowered form carries [`Arg::Reg`], and
/// they must win over the easy-constant table, which aliases the same names to unrelated constants
/// of equal value (`pos1` → `pierce`, `s0` → `cut` in `kit-meta/easy/constants.json`).
pub fn is_register_name(name: &str) -> bool {
    for prefix in ["reg", "pos", "s"] {
        if let Some(rest) = name.strip_prefix(prefix) {
            if !rest.is_empty() && rest.len() <= 3 && rest.bytes().all(|b| b.is_ascii_digit()) {
                return true;
            }
        }
    }
    false
}

/// A writable identifier: a letter or `_`, then letters, digits or `_`.
fn ident(name: &str) -> bool {
    !name.is_empty()
        && name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// A Native global (`$g_x`, or `$`less in some lowered forms) as the language writes it:
/// `global.g_x`. `None` when what follows `$` is not an identifier the parser can read back.
/// Atlas membership is deliberately not required: the atlas' `globals` list is `variables.txt`
/// only, and Native operations also carry globals it does not list (e.g. `$g_cheat_mode`).
pub fn global_spelling(name: &str) -> Option<String> {
    let name = name.strip_prefix('$').unwrap_or(name);
    ident(name).then(|| format!("global.{name}"))
}

/// A writable place as the language writes it: a local's bare name, `global.<name>`, register `n`
/// as `reg{n}`, or a register name (`reg0`/`s5`/`pos3`) as written. Anything else is a value in
/// Native, never a place the language can write.
pub fn place_spelling(arg: &Arg) -> Option<String> {
    match arg {
        Arg::Local(name) => {
            let name = name.trim_start_matches(':');
            ident(name).then(|| name.to_owned())
        }
        Arg::Global(name) => global_spelling(name),
        Arg::Reg(n) => Some(format!("reg{n}")),
        Arg::Name(name) if is_register_name(name) => Some(name.clone()),
        Arg::Int(_) | Arg::Name(_) | Arg::Text(_) | Arg::ScriptIndex(_) => None,
    }
}

/// The object-kind guard `Viewer` applies: an object written with a kind prefix (`troop.player`)
/// must be of the word's own kind; a bare local carries no kind to check. A number is never an
/// object (`1.script_param` is not a spelling the language reads — a misclassified numeric
/// parameter must not become a dotted path).
fn object_ok(subject: &str, object: &str) -> bool {
    object.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && (object.split('.').next() == Some(subject) || !object.contains('.'))
}

/// Role-scoped unique-subject tables: `word -> Some(subject)` when exactly one subject in the
/// kit implements that word with an `{object}` step in the given role (e.g. `ui.size` is the
/// only setter named `size`, while `party.size` is the only getter named `size`).
#[derive(Debug, Default)]
pub(crate) struct UniqueSubjects {
    pub set: HashMap<String, Option<String>>,
    pub run: HashMap<String, Option<String>>,
    pub get: HashMap<String, Option<String>>,
    pub cond: HashMap<String, Option<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ViewRole {
    Set,
    Run,
    Get,
    Cond,
}

fn insert_unique(map: &mut HashMap<String, Option<String>>, word: &str, subject: &str) {
    map.entry(word.to_owned())
        .and_modify(|slot| {
            if slot.as_deref() != Some(subject) {
                *slot = None;
            }
        })
        .or_insert_with(|| Some(subject.to_owned()));
}

/// Builds role-scoped `word -> Some(unique_subject)` maps so untyped `global.<name>.<word>` paths
/// render only when a single subject in the kit carries that word in that exact role (`set`, `run`,
/// `get`, or `cond`) — mirroring `lower::props::infer_bare_local_property` 1-to-1.
pub(crate) fn build_unique_subjects(props: &[crate::lower::Property]) -> UniqueSubjects {
    let mut out = UniqueSubjects::default();
    let has_obj = |steps: &[crate::lower::Step]| {
        steps.iter().any(|s| s.args.iter().any(|a| a == "{object}"))
    };
    for prop in props {
        let mut parts = prop.path.split('.');
        let Some(subject) = parts.next() else { continue };
        let Some(tail) = parts.next() else { continue };
        if parts.next().is_some() {
            continue;
        }
        let word = tail.split('(').next().unwrap_or(tail);
        if has_obj(&prop.set) {
            insert_unique(&mut out.set, word, subject);
        }
        if has_obj(&prop.run) {
            insert_unique(&mut out.run, word, subject);
        }
        if has_obj(&prop.get) || has_obj(&prop.cond) {
            insert_unique(&mut out.get, word, subject);
        }
        if has_obj(&prop.cond) {
            insert_unique(&mut out.cond, word, subject);
        }
    }
    out
}

pub(crate) fn object_ok_for(
    unique: &UniqueSubjects,
    role: ViewRole,
    subject: &str,
    word: &str,
    object: &str,
) -> bool {
    if object_ok(subject, object) {
        return true;
    }
    let map = match role {
        ViewRole::Set => &unique.set,
        ViewRole::Run => &unique.run,
        ViewRole::Get => &unique.get,
        ViewRole::Cond => &unique.cond,
    };
    object
        .strip_prefix("global.")
        .is_some_and(|g| ident(g))
        && map.get(word).and_then(|s| s.as_deref()) == Some(subject)
}

/// The arithmetic family SAL-B02/F4 owns (mirrors `view_f4::ARITH_OPS`): the generated easy
/// words for these (`value.assign`, `value.add`, `math.add`) are not the spellings the language
/// reads, so H1 never writes them — F4's `x = …` / `x += …` forms stand alone.
const F4_OPS: &[&str] = &[
    "assign",
    "val_add",
    "val_sub",
    "val_mul",
    "val_div",
    "val_mod",
    "val_and",
    "val_or",
    "val_lshift",
    "val_rshift",
    "val_min",
    "val_max",
    "val_clamp",
    "store_add",
    "store_sub",
    "store_mul",
    "store_div",
    "store_mod",
    "store_and",
    "store_or",
    "store_random_in_range",
];

/// Operations a sibling lane owns with its own spelling, which the generic kit words would
/// miswrite (measured on the corpus: `call_script` → `call.script(…)`, `troop_get_slot` →
/// `troop.slot(…)`, `assign` → `value.assign(…)`): script calls (SAL-B03/F5), slot accesses
/// (SAL-B04/F6, including the `*_slot_eq`/`*_slot_ge` conditions), loops (SAL-B05/F7), and the
/// text/position families (SAL-B06/F8: `str_*`, `position_*`, `*_get_position`). H1 leaves every
/// one of these to its lane; the boundary is by operation name shape, never by operand values.
fn sibling_owned(name: &str) -> bool {
    F4_OPS.contains(&name)
        || name.starts_with("call_script")
        || name.starts_with("try_for_")
        || name.starts_with("str_")
        || name.starts_with("position_")
        || name.ends_with("_get_position")
        || name.ends_with("_get_slot")
        || name.ends_with("_set_slot")
        || name.ends_with("_slot_eq")
        || name.ends_with("_slot_ge")
}

impl H1Viewer {
    /// The H1 viewer over the committed kit vocabulary (every word, not only the first each).
    pub fn new() -> H1Viewer {
        let mut run_set: HashMap<String, Vec<Word>> = HashMap::new();
        let mut get: HashMap<String, Vec<GetWord>> = HashMap::new();
        let mut cond: HashMap<String, Vec<CondWord>> = HashMap::new();
        let props = kit_properties(&kit_ops());
        let unique_subjects = build_unique_subjects(&props);
        for prop in props {
            if let [step] = prop.get.as_slice() {
                let word = GetWord { path: prop.path.clone(), args: step.args.clone() };
                let words = get.entry(step.op.clone()).or_default();
                if !words.contains(&word) {
                    words.push(word);
                }
            }
            if let [step] = prop.cond.as_slice() {
                let word = CondWord { path: prop.path.clone(), args: step.args.clone() };
                let words = cond.entry(step.op.clone()).or_default();
                if !words.contains(&word) {
                    words.push(word);
                }
            }
            for step in prop.run.iter().map(|s| (s, false)).chain(prop.set.iter().map(|s| (s, true))) {
                let word = Word { path: prop.path.clone(), args: step.0.args.clone(), set: step.1 };
                let words = run_set.entry(step.0.op.clone()).or_default();
                if !words.contains(&word) {
                    words.push(word);
                }
            }
        }
        H1Viewer { run_set, get, cond, constants: kit_constant_names(), unique_subjects }
    }

    /// One argument as the language writes it, wider than `Viewer::arg` (see the module table):
    /// a kit thing, an easy constant, a number, a quick string, `global.<name>`, `reg<n>`, or a
    /// register name as the kit writes it. `None` when no spelling reads back (a text carrying
    /// `{` or `\`, an unknown name, a global that is not an identifier).
    pub fn arg(&self, atlas: &Atlas, arg: &Arg) -> Option<String> {
        match arg {
            Arg::Int(n) => Some(n.to_string()),
            Arg::Text(text) => {
                let text = text.strip_prefix('@')?;
                // `{` would re-open interpolation and `\` makes the escape ambiguous: both stay
                // with the text lane (F8). A bare `"` is escaped, as the lexer reads `\"`.
                if text.contains(['{', '\\']) {
                    return None;
                }
                Some(format!("\"{}\"", text.replace('"', "\\\"")))
            }
            Arg::Name(name) => {
                // A register name first: the constant table aliases these names (module doc).
                if is_register_name(name) {
                    return Some(name.clone());
                }
                if let Some(easy) = self.constants.get(name) {
                    if atlas.constant(name).is_some() {
                        return Some(easy.clone());
                    }
                }
                let (table, entry) = atlas.resolve_ref(name)?;
                let entry_name = entry.name.as_deref()?;
                if !entry_name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    return None;
                }
                Some(format!("{}.{}", singular(table), entry_name.to_lowercase()))
            }
            // A local of the block (`:town` → `town`), as `Viewer::arg` writes it.
            Arg::Local(name) => {
                let name = name.trim_start_matches(':');
                (!name.is_empty()).then(|| name.to_owned())
            }
            Arg::Global(name) => global_spelling(name),
            Arg::Reg(n) => Some(format!("reg{n}")),
            Arg::ScriptIndex(_) => None,
        }
    }

    /// One operation as a line of the language, or `None` when this fallback cannot write it:
    /// a run/set kit word over the extended operands (exact arity, else a run word with the
    /// trailing Native arguments appended), else a single-step getter as one assignment.
    pub fn line(&self, atlas: &Atlas, op: &Op) -> Option<String> {
        if op.neg || op.this_or_next || sibling_owned(&op.name) {
            return None;
        }
        if let Some(words) = self.run_set.get(&op.name) {
            for word in words.iter().filter(|w| w.args.len() == op.args.len()) {
                if let Some(line) = self.render_word(atlas, op, word, &[]) {
                    return Some(line);
                }
            }
            // A run word with fewer template arguments than the operation carries: the trailing
            // parameters are optionals the Native call gives explicitly; write them as further
            // call arguments. A setter's `{value}` seat makes the same move ambiguous, so setters
            // never take extras.
            for word in words.iter().filter(|w| !w.set && w.args.len() < op.args.len()) {
                let extra: Option<Vec<String>> = op.args[word.args.len()..]
                    .iter()
                    .map(|arg| self.arg(atlas, arg))
                    .collect();
                if let Some(extra) = extra {
                    if let Some(line) = self.render_word(atlas, op, word, &extra) {
                        return Some(line);
                    }
                }
            }
        }
        self.getter_line(atlas, op)
    }

    /// A run/set word over already-rendered trailing extras (empty for an exact arity match).
    fn render_word(&self, atlas: &Atlas, op: &Op, word: &Word, extra: &[String]) -> Option<String> {
        let mut object = None;
        let mut value = None;
        let mut call_args = Vec::new();
        for (template, arg) in word.args.iter().zip(&op.args) {
            let text = self.arg(atlas, arg)?;
            match template.as_str() {
                "{object}" => object = Some(text),
                "{value}" if word.set => value = Some(text),
                _ => call_args.push(text),
            }
        }
        call_args.extend(extra.iter().cloned());
        let pattern = word.path.split('(').next().unwrap_or(&word.path);
        let (subject, name) = pattern.rsplit_once('.')?;
        let role = if word.set { ViewRole::Set } else { ViewRole::Run };
        let target = match object {
            Some(object) => {
                if !object_ok_for(&self.unique_subjects, role, subject, name, &object) {
                    return None;
                }
                format!("{object}.{name}")
            }
            None => pattern.to_owned(),
        };
        if word.set {
            if !extra.is_empty() {
                return None;
            }
            Some(format!("{target} = {}", value?))
        } else {
            Some(format!("{target}({})", call_args.join(", ")))
        }
    }

    /// A single-step getter word as one assignment: `<dest> = <value>`, where the value is the
    /// property path over the object, or the call form for paths that take arguments. A plain
    /// (non-call) path with further arguments is not rendered: no spelling is invented for it.
    /// The destination must be a writable place in the F4 sense — a local, `global.<name>` or a
    /// numeric register (`reg<n>`, or the name `reg<n>` the `.txt` files carry). A string or
    /// position register destination (`s5`, `pos3`) is not a place the language writes: those
    /// values are text/position expressions, which is the F8 lane's spelling, so such getters
    /// stay raw here instead of being half-written as assignments.
    fn getter_line(&self, atlas: &Atlas, op: &Op) -> Option<String> {
        let words = self.get.get(&op.name)?;
        for word in words.iter().filter(|w| w.args.len() == op.args.len()) {
            let Some(dest_at) = word.args.iter().position(|t| t == "{dest}") else { continue };
            let dest = match &op.args[dest_at] {
                Arg::Name(name) if is_register_name(name) && name.starts_with("reg") => Some(name.clone()),
                _ => place_spelling(&op.args[dest_at]).filter(|_| {
                    !matches!(&op.args[dest_at], Arg::Name(name) if is_register_name(name))
                }),
            };
            let Some(dest) = dest else { continue };
            let mut rendered: Vec<String> = Vec::with_capacity(op.args.len());
            let mut ok = true;
            for (at, arg) in op.args.iter().enumerate() {
                if at == dest_at {
                    rendered.push(dest.clone());
                } else {
                    // K1, as in `Viewer`: a `*_fixed_point` milli argument reads in thousandths.
                    let text = (word.args.get(at).and_then(|template| {
                        crate::view::milli_fixed_value(&op.name, template, arg)
                    }))
                    .or_else(|| self.arg(atlas, arg));
                    match text {
                        Some(text) => rendered.push(text),
                        None => {
                            ok = false;
                            break;
                        }
                    }
                }
            }
            if !ok {
                continue;
            }
            let pattern = word.path.split('(').next().unwrap_or(&word.path);
            let rhs = if word.path.contains('(') {
                // A call-form getter whose first value argument is the subject object
                // (`store_skill_level`: `skill.level({skill_id}, {troop_id})`) reads dotted
                // on that object (`sk.level(t)`), never as a namespace call the language
                // cannot name (`skill.level(sk, t)` does not lower).
                let dotted = pattern.rsplit_once('.').and_then(|(subject, name)| {
                    let object_at = word.args.iter().position(|t| t == "{object}").or_else(|| {
                        word.args.iter().position(|t| {
                            let param = t.trim_matches(|c| c == '{' || c == '}');
                            param == format!("{subject}_id") || param == format!("{subject}_no")
                        })
                    })?;
                    let object = &rendered[object_at];
                    let rest: Vec<String> = rendered
                        .iter()
                        .enumerate()
                        .filter(|(at, _)| *at != dest_at && *at != object_at)
                        .map(|(_, text)| text.clone())
                        .collect();
                    if !object_ok_for(&self.unique_subjects, ViewRole::Get, subject, name, object) {
                        return None;
                    }
                    Some(format!("{object}.{name}({})", rest.join(", ")))
                });
                match dotted {
                    Some(text) => text,
                    None => {
                        let call_args: Vec<String> = rendered
                            .iter()
                            .enumerate()
                            .filter(|(at, _)| *at != dest_at)
                            .map(|(_, text)| text.clone())
                            .collect();
                        format!("{pattern}({})", call_args.join(", "))
                    }
                }
            } else {
                let (subject, name) = match pattern.rsplit_once('.') {
                    Some(pair) => pair,
                    None => continue,
                };
                let object_at = word.args.iter().position(|t| t == "{object}");
                let has_other = word
                    .args
                    .iter()
                    .enumerate()
                    .any(|(at, t)| at != dest_at && Some(at) != object_at && t != "{dest}");
                match object_at {
                    Some(at)
                        if object_ok_for(
                            &self.unique_subjects,
                            ViewRole::Get,
                            subject,
                            name,
                            &rendered[at],
                        ) =>
                    {
                        if has_other {
                            continue;
                        }
                        format!("{}.{name}", rendered[at])
                    }
                    // A number the vocabulary classified as the object (`store_script_param`'s
                    // script_param_no): the word's call form is the spelling that lowers
                    // (`game.script_param(1)`), never a dotted path on a literal.
                    Some(at) if rendered[at].chars().next().is_some_and(|c| c.is_ascii_digit()) => {
                        let call_args: Vec<String> = rendered
                            .iter()
                            .enumerate()
                            .filter(|(i, _)| *i != dest_at)
                            .map(|(_, text)| text.clone())
                            .collect();
                        format!("{pattern}({})", call_args.join(", "))
                    }
                    Some(_) => continue,
                    None => {
                        if has_other {
                            continue;
                        }
                        pattern.to_owned()
                    }
                }
            };
            // A local destination carries its own `let` (as F4's declaring writes do): a bare
            // `x = …` names no place until something declared `x`, and a repeat `let` in a
            // block simply re-assigns the same local.
            return Some(if matches!(op.args[dest_at], Arg::Local(_)) {
                format!("let {dest} = {rhs}")
            } else {
                format!("{dest} = {rhs}")
            });
        }
        None
    }

    /// A condition as an expression over the extended operands: a comparison (`eq/gt/ge/lt/le/neq`
    /// and their `neg|` forms, `is_between` and negated `is_between`), or a yes/no kit word.
    /// `this_or_next` is the caller's grouping, as in `Viewer::condition`.
    pub fn condition(&self, atlas: &Atlas, op: &Op) -> Option<String> {
        if sibling_owned(&op.name) {
            return None;
        }
        let args: Vec<String> = op.args.iter().map(|arg| self.arg(atlas, arg)).collect::<Option<Vec<_>>>()?;
        match op.name.as_str() {
            "eq" | "neq" | "lt" | "le" | "gt" | "ge" => {
                let sign = comparison_sign(&op.name, op.neg)?;
                let [a, b] = args.as_slice() else { return None };
                return Some(format!("{a} {sign} {b}"));
            }
            "is_between" => {
                let [value, lo, hi] = args.as_slice() else { return None };
                return Some(if op.neg {
                    format!("not ({value} >= {lo} and {value} < {hi})")
                } else {
                    format!("{value} >= {lo} and {value} < {hi}")
                });
            }
            _ => {}
        }
        let words = self.cond.get(&op.name)?;
        for word in words.iter().filter(|w| w.args.len() == args.len()) {
            if let Some(text) = render_cond(&self.unique_subjects, &word.path, &word.args, &args) {
                return Some(if op.neg { format!("not {text}") } else { text });
            }
        }
        // A longer Native call on a call-form word: the trailing arguments are call arguments.
        for word in words.iter().filter(|w| w.args.len() < args.len() && w.path.contains('(')) {
            let mut joined = args.clone();
            joined.truncate(word.args.len());
            if let Some(text) = render_cond(&self.unique_subjects, &word.path, &word.args, &joined) {
                // render_cond closed the call; reopen it and append the trailing arguments.
                let text = match text.strip_suffix(')') {
                    Some(open) => format!("{open}, {})", args[word.args.len()..].join(", ")),
                    None => text,
                };
                return Some(if op.neg { format!("not {text}") } else { text });
            }
        }
        None
    }
}

/// The sign of a binary comparison, with `neg|` applied (the same table `view_f3` carries).
fn comparison_sign(name: &str, neg: bool) -> Option<&'static str> {
    Some(match (name, neg) {
        ("eq", false) | ("neq", true) => "==",
        ("eq", true) | ("neq", false) => "!=",
        ("lt", false) | ("ge", true) => "<",
        ("lt", true) | ("ge", false) => ">=",
        ("le", false) | ("gt", true) => "<=",
        ("le", true) | ("gt", false) => ">",
        _ => return None,
    })
}

/// A kit condition word over rendered arguments, as `Viewer::condition` renders it.
fn render_cond(
    unique: &UniqueSubjects,
    path: &str,
    template: &[String],
    args: &[String],
) -> Option<String> {
    debug_assert_eq!(template.len(), args.len());
    let mut object = None;
    let mut call_args = Vec::new();
    for (slot, text) in template.iter().zip(args) {
        if slot == "{object}" {
            object = Some(text.clone());
        } else {
            call_args.push(text.clone());
        }
    }
    let pattern = path.split('(').next().unwrap_or(path);
    let (subject, word) = pattern.rsplit_once('.')?;
    let target = match object {
        Some(object) => {
            if !object_ok_for(unique, ViewRole::Cond, subject, word, &object) {
                return None;
            }
            format!("{object}.{word}")
        }
        None => pattern.to_owned(),
    };
    Some(if path.contains('(') {
        format!("{target}({})", call_args.join(", "))
    } else {
        target
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::Viewer;

    /// A minimal atlas: the operations these tests use, the constants they name (including the
    /// `pos1` alias collision), kit globals as bare names, and four small tables.
    fn atlas() -> Atlas {
        let ops = [
            "troop_raise_attribute", "jump_to_menu", "agent_get_team", "get_player_agent_no",
            "play_sound", "display_message", "check_quest_active", "agent_is_alive", "eq", "gt",
            "ge", "lt", "le", "neq", "is_between",
        ];
        let entries: Vec<String> = ops
            .iter()
            .enumerate()
            .map(|(i, name)| {
                format!(
                    r#"{{"name": "{name}", "code": {}, "line": null, "signature": "", "lhs": false, "can_fail": true, "global_lhs": false}}"#,
                    i + 1
                )
            })
            .collect();
        let json = format!(
            r#"{{"schema": 1, "ops": [{}],
                "hooks": [], "ranges": [],
                "constants": [
                  {{"name": "ca_strength", "value": 0, "module": "m.py", "line": null}},
                  {{"name": "pos1", "value": 1, "module": "m.py", "line": null}},
                  {{"name": "s5", "value": 5, "module": "m.py", "line": null}}
                ],
                "globals": ["g_cheat_mode", "current_town", "g_x"],
                "tables": {{
                  "troops": {{"module": "m.py", "var": "troops", "id_file": null, "id_prefix": "trp", "ref_tag": "trp",
                    "entries": [{{"index": 0, "name": "player", "id": "trp_player", "dup": null, "line": null, "value": "trp_player"}}]}},
                  "menus": {{"module": "m.py", "var": "menus", "id_file": null, "id_prefix": "mnu", "ref_tag": "mnu",
                    "entries": [{{"index": 0, "name": "camp", "id": "mnu_camp", "dup": null, "line": null, "value": "mnu_camp"}}]}},
                  "sounds": {{"module": "m.py", "var": "sounds", "id_file": null, "id_prefix": "snd", "ref_tag": "snd",
                    "entries": [{{"index": 0, "name": "horn", "id": "snd_horn", "dup": null, "line": null, "value": "snd_horn"}}]}}
                }}}}"#,
            entries.join(",")
        );
        Atlas::from_str(&json).expect("the inline atlas is valid")
    }

    fn op(name: &str, args: Vec<Arg>) -> Op {
        Op { name: name.to_owned(), args, neg: false, this_or_next: false }
    }
    fn local(s: &str) -> Arg {
        Arg::Local(format!(":{s}"))
    }
    fn global(s: &str) -> Arg {
        Arg::Global(format!("${s}"))
    }
    fn named(s: &str) -> Arg {
        Arg::Name(s.to_owned())
    }

    /// (operation, expected H1 line) goldens: each is an operation `Viewer::line` leaves today.
    fn golden() -> Vec<(Op, &'static str)> {
        vec![
            // a Native global as a call argument (the old arg gives None, the old line too)
            (
                op("troop_raise_attribute", vec![named("trp_player"), named("ca_strength"), global("g_cheat_mode")]),
                "troop.player.raise_attribute(ca.strength, global.g_cheat_mode)",
            ),
            // a numeric register as a call argument
            (
                op("troop_raise_attribute", vec![named("trp_player"), named("ca_strength"), Arg::Reg(2)]),
                "troop.player.raise_attribute(ca.strength, reg2)",
            ),
            // a register written by its kit name in the .txt form
            (
                op("troop_raise_attribute", vec![named("trp_player"), named("ca_strength"), named("reg2")]),
                "troop.player.raise_attribute(ca.strength, reg2)",
            ),
            // getters read as one assignment, to a register, a register name, and a local
            (op("agent_get_team", vec![Arg::Reg(0), local("a")]), "reg0 = a.team"),
            (op("agent_get_team", vec![named("reg3"), local("a")]), "reg3 = a.team"),
            (op("agent_get_team", vec![local("t"), local("a")]), "let t = a.team"),
            (op("get_player_agent_no", vec![local("a")]), "let a = game.player_agent_no"),
        ]
    }

    #[test]
    fn golden_lines_read_as_expected_and_parse() {
        let viewer = H1Viewer::new();
        let atlas = atlas();
        for (native, want) in golden() {
            assert_eq!(viewer.line(&atlas, &native).as_deref(), Some(want), "{native:?}");
            let src = format!("fn f() {{\n{want}\n}}\n");
            crate::parse("t", "features/t.uw", &src)
                .unwrap_or_else(|errors| panic!("{want:?} must parse: {errors:?}"));
        }
    }

    /// A call-form getter whose subject-id argument is the object reads dotted on it
    /// (`sk.level(t)`), never as a namespace call (`skill.level(sk, t)` does not lower).
    #[test]
    fn call_form_getters_read_dotted_on_their_subject_argument() {
        let viewer = H1Viewer::new();
        let atlas = atlas();
        let store = op(
            "store_skill_level",
            vec![local("x"), local("sk"), named("trp_player")],
        );
        assert_eq!(
            viewer.line(&atlas, &store).as_deref(),
            Some("let x = sk.level(troop.player)")
        );
    }

    #[test]
    fn the_integrated_viewer_writes_these_goldens() {
        // Wired into `Viewer::line` at integration: every golden above now reads through the
        // integrated viewer too (some via the kit word or an F-family first, the rest via H1).
        let viewer = Viewer::new();
        let atlas = atlas();
        for (native, _) in golden() {
            assert!(viewer.line(&atlas, &native).is_some(), "{native:?}");
        }
    }

    #[test]
    fn operands_the_old_arg_cannot_write_get_spellings() {
        let viewer = H1Viewer::new();
        let atlas = atlas();
        assert_eq!(viewer.arg(&atlas, &global("g_cheat_mode")).as_deref(), Some("global.g_cheat_mode"));
        assert_eq!(viewer.arg(&atlas, &Arg::Reg(63)).as_deref(), Some("reg63"));
        assert_eq!(viewer.arg(&atlas, &named("s5")).as_deref(), Some("s5"));
        // the register wins over the constant alias: pos1 must not read as the damage name
        assert_eq!(viewer.arg(&atlas, &named("pos1")).as_deref(), Some("pos1"));
        // a global without `$` (some lowered forms) spells the same
        assert_eq!(viewer.arg(&atlas, &Arg::Global("g_x".into())).as_deref(), Some("global.g_x"));
        // a quick string with a bare quote is escaped; with `{` it stays F8's problem
        assert_eq!(
            viewer.arg(&atlas, &Arg::Text("@Say \"hi\"".into())).as_deref(),
            Some("\"Say \\\"hi\\\"\"")
        );
        assert_eq!(viewer.arg(&atlas, &Arg::Text("@{s5} coins".into())), None);
        assert_eq!(viewer.arg(&atlas, &Arg::Text("@back\\slash".into())), None);
        assert_eq!(viewer.arg(&atlas, &named("totally_unknown_zzz")), None);
        assert_eq!(viewer.arg(&atlas, &Arg::Global("$1bad".into())), None);
    }

    #[test]
    fn comparisons_read_over_extended_operands() {
        let viewer = H1Viewer::new();
        let atlas = atlas();
        let old = Viewer::new();
        let cases: Vec<(Op, &str)> = vec![
            (op("eq", vec![global("g_cheat_mode"), Arg::Int(1)]), "global.g_cheat_mode == 1"),
            (op("eq", vec![Arg::Reg(0), Arg::Int(1)]), "reg0 == 1"),
            (op("lt", vec![local("x"), Arg::Int(3)]), "x < 3"),
            (op("le", vec![local("x"), Arg::Int(3)]), "x <= 3"),
            (op("neq", vec![local("x"), Arg::Int(3)]), "x != 3"),
            (op("is_between", vec![local("x"), Arg::Int(0), Arg::Int(10)]), "x >= 0 and x < 10"),
        ];
        for (native, want) in cases {
            assert_eq!(viewer.condition(&atlas, &native).as_deref(), Some(want), "{native:?}");
        }
        // negated forms flip the sign / wrap the range test (the old condition leaves lt/le/neq
        // and negated is_between, and every global/register operand, unwritten)
        let mut neq = op("eq", vec![local("x"), named("pos1")]);
        neq.neg = true;
        assert_eq!(viewer.condition(&atlas, &neq).as_deref(), Some("x != pos1"));
        assert_eq!(old.condition(&atlas, &neq).as_deref(), Some("x != pos1"), "Viewer::arg now preserves register names over aliased constants too");
        let mut neg_range = op("is_between", vec![local("x"), Arg::Int(0), Arg::Int(10)]);
        neg_range.neg = true;
        assert_eq!(viewer.condition(&atlas, &neg_range).as_deref(), Some("not (x >= 0 and x < 10)"));
        let mut neg_lt = op("lt", vec![local("x"), Arg::Int(3)]);
        neg_lt.neg = true;
        assert_eq!(viewer.condition(&atlas, &neg_lt).as_deref(), Some("x >= 3"));
    }

    #[test]
    fn kit_condition_words_read_over_extended_operands() {
        let viewer = H1Viewer::new();
        let atlas = atlas();
        assert_eq!(
            viewer.condition(&atlas, &op("agent_is_alive", vec![local("a")])).as_deref(),
            Some("a.is_alive")
        );
        assert_eq!(
            viewer.condition(&atlas, &op("agent_is_alive", vec![Arg::Reg(1)])).as_deref(),
            Some("reg1.is_alive")
        );
        let mut negated = op("agent_is_alive", vec![Arg::Reg(1)]);
        negated.neg = true;
        assert_eq!(viewer.condition(&atlas, &negated).as_deref(), Some("not reg1.is_alive"));
    }

    #[test]
    fn what_this_lane_cannot_write_stays_unwritten() {
        let viewer = H1Viewer::new();
        let atlas = atlas();
        let mut negated = op("troop_raise_attribute", vec![named("trp_player"), named("ca_strength"), Arg::Int(3)]);
        negated.neg = true;
        let mut chained = op("troop_raise_attribute", vec![named("trp_player"), named("ca_strength"), Arg::Int(3)]);
        chained.this_or_next = true;
        for native in [
            negated,
            chained,
            // a global in the object seat: the kind guard keeps it raw (module doc, K-item)
            op("jump_to_menu", vec![global("g_next_menu")]),
            // a getter whose destination is not a writable place
            op("agent_get_team", vec![Arg::Int(0), local("a")]),
            op("agent_get_team", vec![named("trp_player"), local("a")]),
            // a string-register destination is a text expression (F8), not an assignment here
            op("str_store_troop_name", vec![named("s5"), named("trp_player")]),
            // an operation no kit word names
            op("totally_unknown_op", vec![Arg::Int(1)]),
            // a comparison is a condition, never a statement line here
            op("eq", vec![local("x"), Arg::Int(1)]),
            // sibling-owned families keep their own spellings (module doc): the generic easy
            // words (`value.assign`, `math.add`, `call.script`, `troop.slot`) must not compete
            op("assign", vec![local("x"), Arg::Int(1)]),
            op("store_add", vec![local("x"), local("a"), local("b")]),
            op("call_script", vec![named("script_game_start")]),
            op("troop_get_slot", vec![local("x"), named("trp_player"), Arg::Int(2)]),
            op("troop_set_slot", vec![named("trp_player"), Arg::Int(2), Arg::Int(5)]),
            op("str_store_string", vec![named("s5"), Arg::Text("@hi".into())]),
            op("try_for_range", vec![local("i"), Arg::Int(0), Arg::Int(10)]),
        ] {
            assert_eq!(viewer.line(&atlas, &native), None, "{native:?}");
        }
        // Unique-subject condition on a global now reads cleanly (`quest.active` is unique to quest
        // and lowers back via `infer_bare_local_property`), while a shared/ambiguous condition word
        // (`is_active` across `agent`/`party`/`presentation`) stays raw.
        assert_eq!(
            viewer.condition(&atlas, &op("check_quest_active", vec![global("g_quest")])).as_deref(),
            Some("global.g_quest.active")
        );
        assert_eq!(
            viewer.condition(&atlas, &op("agent_is_active", vec![global("g_agent")])),
            None
        );
        // sibling-owned slot conditions keep F6's spelling, not the generic cond word
        assert_eq!(
            viewer.condition(&atlas, &op("troop_slot_eq", vec![named("trp_player"), Arg::Int(2), Arg::Int(1)])),
            None
        );
    }

    #[test]
    fn register_names_and_globals_are_recognised_exactly() {
        for yes in ["reg0", "reg63", "pos0", "pos62", "s0", "s63"] {
            assert!(is_register_name(yes), "{yes}");
        }
        for no in ["reg", "pos", "s", "regx", "xreg0", "regs0", "s1234", "trigger_result", "slot_troop_x"] {
            assert!(!is_register_name(no), "{no}");
        }
        assert_eq!(global_spelling("$g_x").as_deref(), Some("global.g_x"));
        assert_eq!(global_spelling("g_x").as_deref(), Some("global.g_x"));
        assert_eq!(global_spelling("$"), None);
        assert_eq!(global_spelling("$1x"), None);
        assert_eq!(place_spelling(&Arg::Reg(7)).as_deref(), Some("reg7"));
        assert_eq!(place_spelling(&named("pos3")).as_deref(), Some("pos3"));
        assert_eq!(place_spelling(&named("trp_player")), None);
        assert_eq!(place_spelling(&Arg::Int(3)), None);
    }
}
