//! Lowering: [`ast::File`]s → [`Lowered`] Native operations (docs/dil/CORE-v0.md §4).
//!
//! The crate's rule holds here too: no property name is written in Rust. A property
//! (`player.name`, `key.held(alt)`, …) is data in `kit-meta/core/properties.toml`; the code below only knows
//! the language's fixed constructs — variables, assignments, `if`/`for`/`let`/`fn`, `on game.start`.
//!
//! Numbers are the language's fixed-point thousandths ([`crate::ast::Expr::Number`]); a property entry says
//! in which unit the engine wants the value (`unit = "int"`: ÷1000, `"percent"`: the percent as written).

pub mod kit;
pub mod time;
pub mod ui;

use std::collections::BTreeMap;
use std::path::Path as FsPath;

use serde::Deserialize;
use uw_atlas::Atlas;

use crate::ast::{
    AssignOp, BinOp, Block, Call, Clock, Expr, File, Ident, Item, Path, RateUnit, Span, Stmt, TextPart,
    VarDecl,
};
use crate::slots::SlotLock;
use crate::{Arg, Error, Lowered, Op};

/// The spawned agent inside the agent-spawn trigger.
const AGENT_LOCAL: &str = ":uw_agent";

/// Where the property vocabulary lives, relative to the repository root.
pub const PROPERTIES_PATH: &str = "kit-meta/core/properties.toml";

/// The vocabulary as committed (so the tests and the build need no path lookup).
const PROPERTIES_TOML: &str = include_str!("../../../../kit-meta/core/properties.toml");

/// Where the player aspect prefixes live, relative to the repository root (ROADMAP A0.9).
pub const ASPECTS_PATH: &str = "kit-meta/core/aspects.toml";

/// The player aspect prefixes as committed.
const ASPECTS_TOML: &str = include_str!("../../../../kit-meta/core/aspects.toml");

/// The hand-made property vocabulary of the core language (CORE-v0 §4).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct CoreData {
    /// One entry per property (`[[property]]` in the TOML).
    #[serde(default, rename = "property")]
    pub properties: Vec<Property>,
    /// Player aspect prefixes checked when resolving `player.<word>` (`[[aspect]]` in `aspects.toml`).
    #[serde(default, rename = "aspect")]
    pub aspects: Vec<Aspect>,
}

/// One player aspect prefix (`path = ["player", "agent"]`, …).
#[derive(Debug, Clone, Deserialize)]
pub struct Aspect {
    pub path: Vec<String>,
}

/// One property: a path pattern and the operations it stands for.
#[derive(Debug, Clone, Deserialize)]
pub struct Property {
    /// Dotted pattern; `{name}` in the last part marks a call argument (`key.held({key})`).
    pub path: String,
    /// Engine unit of the value at this boundary: `int`, `percent` or `text`.
    #[serde(default)]
    pub unit: Option<String>,
    /// Unit the setter's `{value}` takes when the setter has its own (a kit word whose reader and writer are two
    /// operations: `party_get_icon` reads whole units, `party_set_icon` takes a map icon's `id`). `None`: `unit`.
    #[serde(default)]
    pub set_unit: Option<String>,
    /// Operations that write the property's value into `{dest}`.
    #[serde(default)]
    pub get: Vec<Step>,
    /// Operations that store `{value}` into the property.
    #[serde(default)]
    pub set: Vec<Step>,
    /// Operations that test the property (a Native condition).
    #[serde(default)]
    pub cond: Vec<Step>,
    /// Operations of an action: run as a statement, with no value (`scene.town_6_center.jump(0)`).
    #[serde(default)]
    pub run: Vec<Step>,
    /// Other spellings accepted as a call argument (`alt` → `left_alt`).
    #[serde(default)]
    pub aliases: BTreeMap<String, String>,
    /// The getter writes a position register (`{dest}` is one): the value is a position/vector, read as
    /// `.x .y .z` or, as a number, its length (CORE-v0 §4).
    #[serde(default)]
    pub vector: bool,
    /// Generated from the kit vocabulary (`kit-meta/easy/ops.json`), not written by hand.
    #[serde(skip)]
    pub kit: bool,
}

/// One operation template with its arguments (`{dest}`, `{value}`, `{object}`, a call argument or a literal).
#[derive(Debug, Clone, Deserialize)]
pub struct Step {
    pub op: String,
    #[serde(default)]
    pub args: Vec<String>,
}

impl CoreData {
    /// The vocabulary compiled into this build: the hand-made mechanism entries of
    /// `kit-meta/core/properties.toml`, the player aspects of `kit-meta/core/aspects.toml`,
    /// and the engine's own words from the kit vocabulary (`kit-meta/easy/ops.json`, [`kit::kit_properties`]).
    pub fn builtin() -> Result<CoreData, Error> {
        let mut data = CoreData::from_toml(PROPERTIES_TOML, PROPERTIES_PATH)?;
        data.aspects = CoreData::aspects_from_toml(ASPECTS_TOML, ASPECTS_PATH)?;
        data.properties.extend(kit::kit_properties(&kit::kit_ops()));
        Ok(data)
    }

    /// Only the hand-made entries (`kit-meta/core/properties.toml` + `kit-meta/core/aspects.toml`).
    pub fn hand_made() -> Result<CoreData, Error> {
        let mut data = CoreData::from_toml(PROPERTIES_TOML, PROPERTIES_PATH)?;
        data.aspects = CoreData::aspects_from_toml(ASPECTS_TOML, ASPECTS_PATH)?;
        Ok(data)
    }

    /// Parses player aspects TOML (`[[aspect]] path = [...]`).
    pub fn aspects_from_toml(text: &str, origin: &str) -> Result<Vec<Aspect>, Error> {
        #[derive(Deserialize)]
        struct AspectsFile {
            #[serde(default, rename = "aspect")]
            aspects: Vec<Aspect>,
        }
        toml::from_str::<AspectsFile>(text).map(|f| f.aspects).map_err(|error| {
            let at = error.span().map_or(0, |span| span.start);
            let before = text.get(..at).unwrap_or("");
            Error {
                file: origin.to_owned(),
                line: before.matches('\n').count() as u32 + 1,
                message: error.message().to_owned(),
            }
        })
    }

    /// Reads a vocabulary file from disk.
    pub fn from_path(path: impl AsRef<FsPath>) -> Result<CoreData, Error> {
        let path = path.as_ref();
        let origin = path.display().to_string();
        let text = std::fs::read_to_string(path).map_err(|error| Error {
            file: origin.clone(),
            line: 0,
            message: error.to_string(),
        })?;
        CoreData::from_toml(&text, &origin)
    }

    /// Parses vocabulary text; `origin` is the file name the errors point at.
    pub fn from_toml(text: &str, origin: &str) -> Result<CoreData, Error> {
        let mut data: CoreData = toml::from_str(text).map_err(|error| {
            let at = error.span().map_or(0, |span| span.start);
            let before = text.get(..at).unwrap_or("");
            Error {
                file: origin.to_owned(),
                line: before.matches('\n').count() as u32 + 1,
                message: error.message().to_owned(),
            }
        })?;
        if data.aspects.is_empty() {
            data.aspects = CoreData::aspects_from_toml(ASPECTS_TOML, ASPECTS_PATH)?;
        }
        Ok(data)
    }
}

/// Lowers every core file into the operations the build writes into the kit.
///
/// Every error is collected (`file:line`, see [`Error`]) instead of stopping at the first one.
pub fn lower(files: &[File], atlas: &Atlas, data: &CoreData) -> Result<Lowered, Vec<Error>> {
    lower_locked(files, atlas, data, &SlotLock::new())
}

/// [`lower`] for a project that has been built before: every field already in `lock` keeps its slot,
/// new fields get numbers above the kit's and the lock's, and [`Lowered::slot_lock`] is the lock to
/// write back §2).
pub fn lower_locked(files: &[File], atlas: &Atlas, data: &CoreData, lock: &SlotLock) -> Result<Lowered, Vec<Error>> {
    let given = files.len();
    let mut all: Vec<File> = files.to_vec();
    for (feature, text) in STD {
        if files.iter().any(|file| file.feature == *feature) {
            continue; // the project's own file of that name replaces the standard one
        }
        all.push(crate::parse(feature, &format!("std/{feature}.uw"), text)?);
    }
    let files = all.as_slice();
    let mut ctx = Ctx::new(atlas, data);
    ctx.lock = lock.clone();
    let mut errors = Vec::new();
    ctx.declare(files, &mut errors);
    // A feature variable starts with its declared value when the game starts (CORE-v0 §4), so every
    // `game_start` body sees all of them.
    for file in files {
        ctx.enter(file);
        for item in &file.items {
            let Item::Var(decl) = item else { continue };
            if let (Some(kind), Some(_), None) = (&decl.kind, &decl.init, &decl.ty) {
                // A field's start value: agents get it when they spawn (CORE-v0 §5.2).
                if let Err(error) = ctx.init_field(kind, decl) {
                    errors.push(error);
                }
                continue;
            }
            if decl.kind.is_none() {
                if let (Some(troop), Some(init)) = (ctx.text_target(std::slice::from_ref(&decl.name.text)), &decl.init) {
                    ctx.begin_block();
                    let result = ctx.assign_text(&troop, AssignOp::Set, init, decl.span);
                    let ops = ctx.end_block();
                    ctx.start.extend(ops);
                    if let Err(error) = result {
                        errors.push(error);
                    }
                    continue;
                }
            }
            if decl.kind.is_some() || decl.cooldown.is_some() || decl.ty.is_some() {
                continue; // an object field or a list is slots (a cooldown is an error, reported by `declare`)
            }
            if let Err(error) = ctx.init_var(decl) {
                errors.push(error);
            }
        }
    }
    // A standard-library function that cannot be built for this kit is an error only if the project calls it.
    let mut std_errors: Vec<(String, Error)> = Vec::new();
    for (index, file) in files.iter().enumerate() {
        ctx.enter(file);
        let is_std = index >= given; // added from STD after the project's own files
        for item in &file.items {
            if let Err(error) = ctx.item(item) {
                match (is_std, item) {
                    (true, Item::Fn { name, .. }) => std_errors.push((format!("uw_{}_{}", file.feature, name.text), error)),
                    _ => errors.push(error),
                }
            }
        }
    }
    for (feature, name, file, line) in &ctx.cancels {
        if !ctx.after_names.contains_key(&(feature.clone(), name.clone())) {
            errors.push(Error {
                file: file.clone(),
                line: *line,
                message: format!("`cancel {name}`: this feature has no `after … as {name}`"),
            });
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut lowered = ctx.finish();
    let used = drop_unused_std(&mut lowered);
    let failed: Vec<Error> = std_errors.into_iter().filter(|(name, _)| used.contains(name)).map(|(_, error)| error).collect();
    if !failed.is_empty() {
        return Err(failed);
    }
    Ok(lowered)
}


/// The standard library's files as (feature, source): for editors and `uw words --core`.
pub fn std_sources() -> &'static [(&'static str, &'static str)] {
    STD
}

/// The standard library: UW files shipped with the compiler (`crates/uw_core/std/`), lowered with every project.
const STD: &[(&str, &str)] = &[("ui", include_str!("../../std/ui.uw"))];

/// Leaves out every standard-library function no code calls (directly or through another one).
fn drop_unused_std(lowered: &mut Lowered) -> std::collections::BTreeSet<String> {
    let is_std = |script: &str| STD.iter().any(|(feature, _)| script.starts_with(&format!("uw_{feature}_")));
    let calls = |ops: &[Op], into: &mut std::collections::BTreeSet<String>| {
        for op in ops.iter().filter(|op| op.name == "call_script") {
            if let Some(Arg::Name(name)) = op.args.first() {
                into.insert(name.trim_start_matches("script_").to_owned());
            }
        }
    };
    let mut used = std::collections::BTreeSet::new();
    for (_, ops) in lowered.script_appends.iter().chain(&lowered.menu_appends) {
        calls(ops, &mut used);
    }
    for trigger in &lowered.mission_triggers {
        calls(&trigger.conditions, &mut used);
        calls(&trigger.body, &mut used);
    }
    for trigger in &lowered.simple_triggers {
        calls(&trigger.body, &mut used);
    }
    for presentation in &lowered.presentations {
        calls(&presentation.on_load, &mut used);
        calls(&presentation.on_run, &mut used);
        for (_, ops) in &presentation.others {
            calls(ops, &mut used);
        }
    }
    for (_, _, ops) in &lowered.overrides {
        if let Some(ops) = ops {
            calls(ops, &mut used);
        }
    }
    for menu in &lowered.menus {
        calls(&menu.enter, &mut used);
        for option in &menu.options {
            calls(&option.condition, &mut used);
            calls(&option.consequence, &mut used);
        }
    }
    for (_, option) in &lowered.menu_options {
        calls(&option.condition, &mut used);
        calls(&option.consequence, &mut used);
    }
    for line in &lowered.dialog_lines {
        calls(&line.condition, &mut used);
        calls(&line.consequence, &mut used);
    }
    for (_, _, ops) in &lowered.scene_prop_triggers {
        calls(ops, &mut used);
    }
    for (name, ops) in &lowered.scripts {
        if !is_std(name) {
            calls(ops, &mut used);
        }
    }
    // A used standard function may call another one.
    loop {
        let before = used.len();
        for (name, ops) in &lowered.scripts {
            if is_std(name) && used.contains(name) {
                calls(ops, &mut used);
            }
        }
        if used.len() == before {
            break;
        }
    }
    lowered.scripts.retain(|(name, _)| !is_std(name) || used.contains(name));
    used
}

/// A value and its scale: the language's thousandths, or the engine's own number (an id, a 0/1 flag).
enum Scaled {
    Lang(Arg),
    Engine(Arg),
}

/// A declared place that is written with `assign`/`val_*`: a local or a UW global.
enum Var {
    Local(String),
    Global { name: String, range: Option<(i64, i64)> },
}

/// A declared list (`var cells: list[64]`, `var troop.notes: list[8]`): `len` elements in consecutive slots of
/// `kind` from `base` on. A feature's list lives on the first troop of the kit (hidden from the modder), an
/// object's list on that object.
#[derive(Debug, Clone, Copy)]
struct List {
    base: i64,
    len: i64,
}

/// The kind each element of a feature list holds (`list[4] of ui`), per (feature, name).
type ListKinds = BTreeMap<(String, String), String>;

/// A declared object field (`var agent.stamina`).
struct Field {
    slot: i64,
    range: Option<(i64, i64)>,
    /// Where it was declared, for the "already declared" message.
    file: String,
    line: u32,
}

/// The property entry that matched a path.
struct Hit {
    prop: usize,
}

/// A value substituted into an operation template: a lowered value, or a bare name (a constant to resolve).
enum SubArg {
    Arg(Arg),
    Name(String),
}

/// What `{…}` placeholders mean while one property entry is written out.
///
/// The object stays a path: it is only lowered when an operation asks for it (`{object}`), so `player.name`
/// never has to make sense of the word `player` on its own.
struct Subst<'p> {
    object: Option<&'p Path>,
    value: Option<Arg>,
    args: Vec<(String, SubArg)>,
}

impl Subst<'_> {
    fn arg(&self, name: &str) -> Option<&Arg> {
        // A call argument wins: a kit action's parameter may itself be called `value` (`raise_skill`).
        if let Some((_, SubArg::Arg(arg))) = self.args.iter().find(|(key, _)| key == name) {
            return Some(arg);
        }
        match name {
            // A value-producing entry writes into `{dest}`; a set entry takes the same argument as `{value}`.
            "dest" | "value" => self.value.as_ref(),
            _ => None,
        }
    }

    fn text(&self, name: &str) -> Option<&str> {
        self.args.iter().find(|(key, _)| key == name).and_then(|(_, arg)| match arg {
            SubArg::Name(text) => Some(text.as_str()),
            SubArg::Arg(_) => None,
        })
    }
}

/// A local in scope: its Native name (`:a`) and, when it holds an object, that object's kind (`agent`).
/// A local with a kind holds the engine's id as it is (not thousandths), and its properties are the kind's
/// (CORE decision "türlü değerler": a value's properties come from its kind, not from the words in the path).
#[derive(Debug, Clone)]
struct Local {
    name: String,
    kind: Option<String>,
}

/// The lowering state: the vocabulary, the declarations of all files, and the block being written.
///
/// Later tasks extend this context (continuous blocks, UI, the start flow); [`Ctx::expr`],
/// [`Ctx::place_set`], [`Ctx::temp`], [`Ctx::slot_for`], [`Ctx::global_for`], [`Ctx::begin_block`] and
/// [`Ctx::end_block`] are the handles they build on.
pub struct Ctx<'a> {
    atlas: &'a Atlas,
    data: &'a CoreData,
    /// Blocks being filled; the last one receives the operations.
    blocks: Vec<Vec<Op>>,
    next_temp: usize,
    /// Vector values handed out so far (rotates over the compiler's position registers).
    next_pos: usize,
    /// Temporary position registers currently pinned by an in-flight expression/call so another
    /// argument in the same expression cannot overwrite them.
    pos_pins: Vec<String>,
    /// The file being lowered (`file:line` in messages).
    file: String,
    /// The feature being lowered (the namespace of its variables and constants).
    feature: String,
    /// Constants per (feature, name).
    consts: BTreeMap<(String, String), Expr>,
    /// User-defined `fn` items per (feature, name) → (arity, returns_value).
    fns: BTreeMap<(String, String), (usize, bool)>,
    /// Feature variables per (feature, name) with their optional range.
    globals: BTreeMap<(String, String), Option<(i64, i64)>>,
    /// Object fields per (kind, name).
    fields: BTreeMap<(String, String), Field>,
    /// All scalar object field identities `(slot_space, name)` pre-collected before allocation,
    /// so list-bound checks see scalars declared after a list without changing allocation order.
    declared_scalars: std::collections::BTreeSet<(String, String)>,
    /// Functions that return an object (`fn panel(…): ui`), per (feature, name) → kind.
    fn_kinds: BTreeMap<(String, String), String>,
    /// Feature variables that hold an object (`var b: ui`), per (feature, name) → kind.
    global_kinds: BTreeMap<(String, String), String>,
    /// Text variables (`var title: text`) and the hidden troop whose name holds each (`trp_uwtext_<feature>_<name>`).
    texts: BTreeMap<(String, String), String>,
    /// Menus declared in the project (`menu NAME`) and their kit id (`mnu_uw_<feature>_<name>`).
    menus: BTreeMap<(String, String), String>,
    /// Menus and kit-menu options built so far.
    own_menus: Vec<crate::Menu>,
    menu_options: Vec<(String, crate::MenuOpt)>,
    dialog_lines: Vec<crate::DialogLine>,
    /// New records by (kind, id) → their kit reference (`trp_riverguard`), so code names them like the kit's.
    new_refs: BTreeMap<(String, String), String>,
    new_records: Vec<crate::NewRecord>,
    scene_prop_triggers: Vec<(String, String, Vec<Op>)>,
    /// Screens (`screen calc { … }`) per (feature, name) → the presentation id.
    screens: BTreeMap<(String, String), String>,
    /// The presentations those screens became.
    screen_presentations: Vec<crate::Presentation>,
    /// Feature lists per (feature, name).
    global_lists: BTreeMap<(String, String), List>,
    /// Object lists per (kind, name).
    field_lists: BTreeMap<(String, String), List>,
    /// Element kinds of feature lists.
    list_kinds: ListKinds,
    /// Slot numbers already given out, per (kind, name).
    slots: BTreeMap<(String, String), i64>,
    /// Next free slot per kind.
    next_slot: BTreeMap<String, i64>,
    /// Slots kept from earlier builds plus the ones given out now (`slots.lock`).
    lock: SlotLock,
    /// `let`/parameter/`for` locals in scope, innermost last.
    locals: Vec<BTreeMap<String, Local>>,
    /// Constants being expanded, to catch a cycle.
    resolving: Vec<(String, String)>,
    /// Scripts made from `fn` items.
    scripts: Vec<(String, Vec<Op>)>,
    /// Operations appended to `game_start`.
    start: Vec<Op>,
    /// Continuous blocks (`while`) in source order: the body of the mission dispatcher.
    frame: Vec<Op>,
    frame_items: Vec<time::FrameItem>,
    /// True while lowering a continuous block (a rate `15 per second` is allowed there).
    continuous: bool,
    /// Nesting of `stmts` calls: 1 = the outermost block of a function, event or timed block. A `return` deeper than
    /// that sets `RET_FLAG` and every statement after it in an outer block is guarded by it (early return).
    stmts_depth: usize,
    /// `every`/`after` blocks for the dispatchers.
    timed: Vec<time::Timed>,
    /// Per feature: `every` blocks and unnamed `after`s numbered so far.
    every_count: BTreeMap<String, usize>,
    after_count: BTreeMap<String, usize>,
    /// Named `after`s per (feature, name) → line.
    after_names: BTreeMap<(String, String), u32>,
    /// `cancel NAME`s, checked once every file is lowered: (feature, name, file, line).
    cancels: Vec<(String, String, String, u32)>,
    /// Something reads the mission clock: the mission dispatcher must run even with no block in it.
    mission_clock: bool,
    /// `ui.*` parts of the HUD presentation, in source order.
    hud: Vec<ui::HudPart>,
    /// Per feature: `on key.released` blocks numbered so far (their key-state globals).
    key_count: BTreeMap<String, usize>,
    /// Agent field start values, run by the agent-spawn trigger (the agent is in `:uw_agent`).
    agent_init: Vec<Op>,
    /// Triggers from `on mission.<event>` items.
    mission_events: Vec<crate::MissionTrigger>,
    /// `on menu.<name>.enter` blocks per menu (name without its tag), appended to the menu's enter block.
    menu_appends: Vec<(String, Vec<Op>)>,
    /// String registers handed out so far for text values (rotates over the compiler's own `s60..s67`).
    next_str: usize,
    /// Number registers handed out so far for texts with values (rotates over `reg52..reg59`).
    next_text_reg: usize,
}

impl<'a> Ctx<'a> {
    pub fn new(atlas: &'a Atlas, data: &'a CoreData) -> Ctx<'a> {
        Ctx {
            atlas,
            data,
            blocks: vec![Vec::new()],
            next_temp: 0,
            next_pos: 0,
            pos_pins: Vec::new(),
            file: String::new(),
            feature: String::new(),
            consts: BTreeMap::new(),
            fns: BTreeMap::new(),
            globals: BTreeMap::new(),
            fields: BTreeMap::new(),
            declared_scalars: std::collections::BTreeSet::new(),
            global_kinds: BTreeMap::new(),
            texts: BTreeMap::new(),
            menus: BTreeMap::new(),
            own_menus: Vec::new(),
            menu_options: Vec::new(),
            dialog_lines: Vec::new(),
            new_refs: BTreeMap::new(),
            new_records: Vec::new(),
            scene_prop_triggers: Vec::new(),
            fn_kinds: BTreeMap::new(),
            screens: BTreeMap::new(),
            screen_presentations: Vec::new(),
            global_lists: BTreeMap::new(),
            field_lists: BTreeMap::new(),
            list_kinds: BTreeMap::new(),
            slots: BTreeMap::new(),
            next_slot: BTreeMap::new(),
            lock: SlotLock::new(),
            locals: Vec::new(),
            resolving: Vec::new(),
            scripts: Vec::new(),
            start: Vec::new(),
            frame: Vec::new(),
            frame_items: Vec::new(),
            continuous: false,
            stmts_depth: 0,
            timed: Vec::new(),
            every_count: BTreeMap::new(),
            after_count: BTreeMap::new(),
            after_names: BTreeMap::new(),
            cancels: Vec::new(),
            mission_clock: false,
            hud: Vec::new(),
            key_count: BTreeMap::new(),
            agent_init: Vec::new(),
            mission_events: Vec::new(),
            menu_appends: Vec::new(),
            next_str: 0,
            next_text_reg: 0,
        }
    }

    /// A fresh local for an intermediate value.
    pub fn temp(&mut self) -> Arg {
        let name = format!(":_uw{}", self.next_temp);
        self.next_temp += 1;
        Arg::Local(name)
    }

    /// The Native global of a feature variable (CORE-v0 §4: `$uw_<feature>_<name>`).
    pub fn global_for(feature: &str, name: &str) -> String {
        format!("$uw_{feature}_{name}")
    }

    /// The slot of a field (CORE-v0 §4): its number in `slots.lock` if it has one, otherwise one above
    /// every `slot_<kind>_*` constant of the atlas and every number the lock already holds.
    pub fn slot_for(&mut self, kind: &str, name: &str) -> i64 {
        // a town, castle or village is a party: one numbering for all their fields (`slots.lock` `[party]`)
        let kind = slot_space(kind);
        let key = (kind.to_owned(), name.to_owned());
        if let Some(slot) = self.slots.get(&key) {
            return *slot;
        }
        let slot = match self.lock.get(kind, name) {
            Some(locked) => locked,
            None => {
                let above_kit = self.highest_slot(kind) + 1;
                let above_lock = self.lock.highest(kind).map_or(above_kit, |h| h + 1);
                let next = self.next_slot.get(kind).copied().unwrap_or(above_kit);
                let slot = above_kit.max(above_lock).max(next);
                self.lock.insert(kind, name, slot);
                slot
            }
        };
        let next = self.next_slot.get(kind).copied().unwrap_or(i64::MIN).max(slot + 1);
        self.next_slot.insert(kind.to_owned(), next);
        self.slots.insert(key, slot);
        slot
    }

    /// A block of `len` consecutive slots of `kind` for the list `name`: `name = base` in `[<kind>]` and
    /// `name = base + len` (one past the last element) in `[list_end_<kind>]`. Separate metadata prevents
    /// list bounds from colliding with scalar fields named `<name>_end`, while existing unambiguous legacy
    /// `<name>_end` entries in `[<kind>]` remain supported. Saved games store slots by number, so a block
    /// never moves: it must lie strictly above the kit's own slot range, may grow only into slots nobody
    /// else holds, and a smaller list keeps its whole block reserved.
    fn list_block(&mut self, kind: &str, name: &str, len: i64, span: Span) -> Result<i64, Error> {
        let kind = slot_space(kind);
        let native_top = self.highest_slot(kind);
        let end_table = format!("{LIST_END_LOCK}{kind}");
        let legacy_end_name = format!("{name}_end");
        let new_end = self.lock.get(&end_table, name);
        let scalar_uses_legacy = self.declared_scalars.contains(&(kind.to_owned(), legacy_end_name.clone()));
        let legacy_end = if new_end.is_none() && !scalar_uses_legacy {
            self.lock.get(kind, &legacy_end_name)
        } else {
            None
        };
        if let Some(base) = self.lock.get(kind, name) {
            let Some(end) = new_end.or(legacy_end).filter(|&end| end > base) else {
                return Err(self.error(
                    span,
                    &format!(
                        "'{kind}.{name}' is already locked at slot {base} in slots.lock as a single field \
                         (not a list); give the list a new name"
                    ),
                ));
            };
            if base <= native_top {
                return Err(self.error(
                    span,
                    &format!(
                        "list '{name}' has base slot {base} in slots.lock, but the kit uses slots up to {native_top} on every {kind} \
                         (its slot_* constants and ranges): this list overlaps Native's data. Delete its lines from slots.lock \
                         to give it free slots (old saves lose this list's values)"
                    ),
                ));
            }
            let effective_end = if base + len > end {
                let taken = self
                    .lock
                    .fields()
                    .filter(|(k, n, _)| {
                        *k == kind
                            && *n != name
                            && !(legacy_end.is_some() && *n == legacy_end_name.as_str())
                    })
                    .any(|(_, other_name, other_slot)| {
                        let other_is_scalar = self.declared_scalars.contains(&(kind.to_owned(), other_name.to_owned()));
                        let other_end = self
                            .lock
                            .get(&end_table, other_name)
                            .or_else(|| {
                                (!other_is_scalar)
                                    .then(|| {
                                        self.lock
                                            .get(kind, &format!("{other_name}_end"))
                                            .filter(|&e| e > other_slot)
                                    })
                                    .flatten()
                            })
                            .unwrap_or(other_slot + 1);
                        other_slot < base + len && other_end > end
                    });
                if taken {
                    return Err(self.error(
                        span,
                        &format!(
                            "list '{name}' grew to {len} elements, but the slots after its old {} are held by another field \
                             (saved games keep values by slot number); give the bigger list a new name",
                            end - base
                        ),
                    ));
                }
                self.lock.insert(&end_table, name, base + len);
                base + len
            } else {
                end
            };
            let next = self.next_slot.get(kind).copied().unwrap_or(i64::MIN).max(effective_end + 1);
            self.next_slot.insert(kind.to_owned(), next);
            return Ok(base);
        }
        let base = self.slot_for(kind, name);
        if base <= native_top {
            return Err(self.error(span, &format!("list '{name}' is below the kit's own slot_{kind}_* numbers")));
        }
        self.lock.insert(&end_table, name, base + len);
        let next = self.next_slot.get(kind).copied().unwrap_or(i64::MIN).max(base + len + 1);
        self.next_slot.insert(kind.to_owned(), next);
        Ok(base)
    }

    /// `var title: text` (or `var title = "…"`): a feature variable that holds text. Warband keeps no text
    /// value of its own between frames except the names of objects, so each text variable gets a hidden troop
    /// whose name is the value (the mods' idiom, saved with the game). Its place among the troops is kept in
    /// `slots.lock` (`[text]`) so old saves find their texts where they left them.
    fn declare_text(&mut self, decl: &VarDecl) -> Result<(), Error> {
        if decl.range.is_some() {
            return Err(self.error(decl.span, "a text has no range (`in lo..hi` is for numbers)"));
        }
        let key = (self.feature.clone(), decl.name.text.clone());
        if self.texts.contains_key(&key) || self.globals.contains_key(&key) || self.global_lists.contains_key(&key) {
            return Err(self.error(decl.span, &format!("'{}' is declared twice", decl.name.text)));
        }
        let id = text_record(&format!("{}_{}", self.feature, decl.name.text));
        self.lock_appended("troops", &id);
        self.texts.insert(key, format!("trp_{id}"));
        Ok(())
    }

    /// The place of a record appended to `table` (`[new_<table>]` in `slots.lock`): kept, or the next free one.
    fn lock_appended(&mut self, table: &str, id: &str) {
        let lock_table = format!("{APPENDED_LOCK}{table}");
        if self.lock.get(&lock_table, id).is_none() {
            let next = self.lock.highest(&lock_table).map_or(0, |n| n + 1);
            self.lock.insert(&lock_table, id, next);
        }
    }

    /// `global.current_town`: one of the kit's own global variables (`$current_town`, from the kit's `variables.txt`).
    /// Its value is the engine's, as it is: an object's id or a whole number (`global.g_cheat_mode == 1`).
    fn kit_global(&self, parts: &[String], span: Span) -> Result<Option<Arg>, Error> {
        let [head, name] = parts else { return Ok(None) };
        if head != "global" || self.local(head).is_some() || self.globals.contains_key(&(self.feature.clone(), head.clone())) {
            return Ok(None);
        }
        if self.atlas.globals.is_empty() {
            return Err(self.error(span, "this atlas has no list of the kit's globals; dump it again (docs/DEVELOPMENT.md, atlas)"));
        }
        if !self.atlas.has_global(name) {
            return Err(self.error(span, &format!("the kit has no global variable '{name}' (its globals are in variables.txt)")));
        }
        Ok(Some(Arg::Global(format!("${name}"))))
    }

    /// True when `e` is a kit global (`global.x`) or a kit slot (`t.occupation`): it holds the engine's whole value,
    /// not thousandths.
    fn is_kit_global(&self, e: &Expr) -> bool {
        let Expr::Path(path) = e else { return false };
        let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
        (parts.len() == 2 && parts[0] == "global" && self.local("global").is_none() && self.atlas.has_global(&parts[1]))
            || self.kit_slot_target(&parts).is_some()
    }

    /// `t.occupation`: one of the kit's own slots of an object (`slot_troop_occupation`, from kit-meta/easy/slots.json),
    /// when the name is no UW field. Read and written as the engine holds it (an id or a whole number).
    fn kit_slot_target(&self, parts: &[String]) -> Option<(String, String)> {
        if parts.len() < 2 || self.field_target(parts).is_some() {
            return None;
        }
        let last = parts.last()?;
        let object = self.kind_words(&parts[..parts.len() - 1]);
        let kind = object.last()?;
        let native = kit::kit_slot(&format!("{kind}.{last}"))?;
        self.atlas.constant(native)?;
        Some((kind.clone(), native.to_owned()))
    }

    /// A value as UW numbers are held (thousandths): a kit global or slot, which holds whole units, is scaled up.
    fn lang_value(&mut self, e: &Expr) -> Result<Arg, Error> {
        if !self.is_kit_global(e) {
            return self.expr(e);
        }
        let span = e.span();
        let raw = self.expr(e)?;
        let temp = self.temp();
        self.emit("store_mul", vec![temp.clone(), raw, Arg::Int(1000)], span)?;
        Ok(temp)
    }

    /// A value with its scale: a colour (`#RRGGBB`), a bool, an object-typed expression, or a path to an
    /// engine value is the engine's own number; every other expression is a UW number (thousandths).
    fn scaled_value(&mut self, e: &Expr) -> Result<Scaled, Error> {
        match e {
            Expr::Color { rgb, .. } => Ok(Scaled::Engine(Arg::Int(i64::from(*rgb)))),
            Expr::Bool { value, .. } => Ok(Scaled::Engine(Arg::Int(i64::from(*value)))),
            Expr::Path(path) => self.value_path_lang(path, false),
            other if self.expr_kind(other).is_some() => self.expr(other).map(Scaled::Engine),
            other => self.expr(other).map(Scaled::Lang),
        }
    }

    /// A value as the engine holds it: a number in whole units, an object/colour/bool as its raw value.
    fn engine_value(&mut self, value: &Expr) -> Result<Arg, Error> {
        if let Expr::Color { rgb, .. } = value {
            return Ok(Arg::Int(i64::from(*rgb)));
        }
        if let Expr::Bool { value, .. } = value {
            return Ok(Arg::Int(i64::from(*value)));
        }
        if self.is_kit_global(value) || self.expr_kind(value).is_some() {
            return self.expr(value);
        }
        if let Expr::Path(path) = value {
            // a kit constant (`slto.kingdom_hero`), kit getter, or other engine value stays as it is
            return self.value_path_in(path, true);
        }
        let span = value.span();
        let arg = self.expr(value)?;
        self.to_engine(arg, span)
    }

    /// The hidden troop of the text variable a path names (`title`, `other.title`), if it is one.
    fn text_target(&self, parts: &[String]) -> Option<String> {
        let key = match parts {
            [name] if self.local(name).is_none() => (self.feature.clone(), name.clone()),
            [feature, name] => (feature.clone(), name.clone()),
            _ => return None,
        };
        self.texts.get(&key).cloned()
    }

    /// A text value as a string register: a quick string is stored into one, a register is used as it is.
    fn text_reg(&mut self, value: Arg, span: Span) -> Result<Arg, Error> {
        match value {
            Arg::Text(text) => {
                let reg = self.str_reg();
                self.emit("str_store_string", vec![reg.clone(), Arg::Text(text)], span)?;
                Ok(reg)
            }
            Arg::Name(name) if is_str_reg(&name) => Ok(Arg::Name(name)),
            _ => Err(self.error(span, "a text variable holds text; to keep a number as text write it inside one: `\"{n}\"`")),
        }
    }

    /// `title = "…"` / `title += "…"`: the value goes into the hidden troop's name.
    fn assign_text(&mut self, troop: &str, op: AssignOp, value: &Expr, span: Span) -> Result<(), Error> {
        let value = self.expr(value)?;
        let reg = match op {
            AssignOp::Set => self.text_reg(value, span)?,
            AssignOp::Add => {
                let Arg::Name(piece) = self.text_reg(value, span)? else { unreachable!("text_reg gives a register") };
                let old = self.str_reg();
                self.troop_name_steps(troop, old.clone(), false, span)?;
                let Arg::Name(old_name) = &old else { unreachable!("str_reg gives a register") };
                let joined = self.str_reg();
                let text = format!("@{{{old_name}}}{{{piece}}}");
                self.emit("str_store_string", vec![joined.clone(), Arg::Text(text)], span)?;
                joined
            }
            _ => return Err(self.error(span, "a text only takes `=` and `+=` (add text at its end)")),
        };
        self.troop_name_steps(troop, reg, true, span)
    }

    /// The kit's own `troop.name` getter (into `value`) or setter (from `value`) on a hidden troop: the
    /// storage of text variables.
    fn troop_name_steps(&mut self, troop: &str, value: Arg, set: bool, span: Span) -> Result<(), Error> {
        let steps = self
            .data
            .properties
            .iter()
            .filter(|prop| prop.path == "troop.name")
            .map(|prop| if set { prop.set.clone() } else { prop.get.clone() })
            .find(|steps| !steps.is_empty())
            .ok_or_else(|| self.error(span, "the kit has no `troop.name` to keep a text in"))?;
        for step in steps {
            let mut args = Vec::with_capacity(step.args.len());
            for arg in &step.args {
                args.push(match arg.as_str() {
                    "{object}" => Arg::Name(troop.to_owned()),
                    "{dest}" | "{value}" => value.clone(),
                    other => self.literal(other, span)?,
                });
            }
            self.emit(&step.op, args, span)?;
        }
        Ok(())
    }

    /// `var cells: list[64]` (a feature's list) or `var troop.notes: list[8]` (a list on every object of a kind).
    fn declare_list(&mut self, decl: &VarDecl, ty: &crate::ast::TypeExpr) -> Result<(), Error> {
        if ty.name.text != "list" && ty.size.is_none() && decl.kind.is_none() && self.is_kind(&ty.name.text) {
            // `var b: ui`: a feature variable that holds an object (the engine's id, as it is).
            if decl.init.is_some() || decl.range.is_some() {
                return Err(self.error(decl.span, "an object variable starts empty; set it in code (`b = ui.button(\"7\")`)"));
            }
            let key = (self.feature.clone(), decl.name.text.clone());
            self.globals.insert(key.clone(), None);
            self.global_kinds.insert(key, ty.name.text.clone());
            return Ok(());
        }
        if ty.name.text != "list" {
            return Err(self.error(ty.span, &format!("'{}' is not a type a variable can have yet; `list[N]` is", ty.name.text)));
        }
        let Some(size) = &ty.size else {
            return Err(self.error(ty.span, "a list needs its number of elements: `list[10]`"));
        };
        let milli = self.const_value(size)?;
        if milli % 1000 != 0 || !(1_000..=4_096_000).contains(&milli) {
            return Err(self.error(ty.span, "a list has a whole number of elements, 1 to 4096"));
        }
        let len = milli / 1000;
        if decl.init.is_some() || decl.range.is_some() {
            return Err(self.error(decl.span, "a list starts with every element 0; set elements with `name[i] = v`"));
        }
        match &decl.kind {
            Some(kind) => {
                if !self.is_kind(&kind.text) {
                    return Err(self.error(kind.span, &format!("'{}' is not a kind of object", kind.text)));
                }
                let key = (kind.text.clone(), decl.name.text.clone());
                if self.field_lists.contains_key(&key) || self.fields.contains_key(&key) {
                    return Err(self.error(decl.span, &format!("'{}.{}' is declared twice", kind.text, decl.name.text)));
                }
                let base = self.list_block(&kind.text, &decl.name.text, len, decl.span)?;
                self.field_lists.insert(key, List { base, len });
            }
            None => {
                self.list_holder(decl.span)?;
                self.lock_appended("troops", LIST_STORE);
                let key = (self.feature.clone(), decl.name.text.clone());
                if self.global_lists.contains_key(&key) || self.globals.contains_key(&key) {
                    return Err(self.error(decl.span, &format!("'{}' is declared twice", decl.name.text)));
                }
                let lock_name = format!("uwlist_{}_{}", self.feature, decl.name.text);
                let base = self.list_block("troop", &lock_name, len, decl.span)?;
                if let Some(of) = &ty.of {
                    if !self.is_kind(&of.text) {
                        return Err(self.error(of.span, &format!("'{}' is not a kind of object", of.text)));
                    }
                    self.list_kinds.insert(key.clone(), of.text.clone());
                }
                self.global_lists.insert(key, List { base, len });
            }
        }
        Ok(())
    }

    /// The object that holds feature lists: a hidden troop of the mod's own (`trp_uwstore`, appended like a text
    /// variable's troop), so no list ever writes into a slot the kit uses on its own troops (A0.3; the kit's first
    /// troop is the player, whose slots hold Native data). The modder never sees it.
    fn list_holder(&self, span: Span) -> Result<Arg, Error> {
        if !self.atlas.tables.iter().any(|(name, table)| table.ref_tag.is_some() && singular(name) == "troop") {
            return Err(self.error(span, "a list needs the kit's troops table (a hidden troop holds the list)"));
        }
        Ok(Arg::Name(format!("trp_{LIST_STORE}")))
    }

    /// The list a path names, with its slot kind and the object holding it: `cells` / `other.cells` (a feature
    /// list) or `t.notes` / `troop.player.notes` (an object list). `None` when the path is not a list.
    fn list_target(&mut self, path: &Path) -> Result<Option<(List, String, Arg)>, Error> {
        let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
        let feature_key = match parts.as_slice() {
            [name] if self.local(name).is_none() => Some((self.feature.clone(), name.clone())),
            [feature, name] => Some((feature.clone(), name.clone())),
            _ => None,
        };
        if let Some(key) = feature_key {
            if let Some(list) = self.global_lists.get(&key).copied() {
                return Ok(Some((list, "troop".to_owned(), self.list_holder(path.span)?)));
            }
        }
        if parts.len() >= 2 {
            let last = &parts[parts.len() - 1];
            let object = self.kind_words(&parts[..parts.len() - 1]);
            let object_kind = if object.len() == 2 && self.record_ref(&object).is_some() {
                Some(object[0].clone())
            } else {
                object.last().cloned()
            };
            if let Some(kind) = object_kind {
                if let Some(list) = self.field_lists.get(&(kind.clone(), last.clone())).copied() {
                    let holder = self.object_of(path)?;
                    return Ok(Some((list, kind, holder)));
                }
            }
        }
        Ok(None)
    }

    /// The slot of element `index` (a UW number): `base + index` in a fresh local, with the index in whole units.
    fn element_slot(&mut self, list: List, index: &Expr, span: Span) -> Result<(Arg, Option<Arg>), Error> {
        if let Expr::Number { milli, .. } = index {
            if milli % 1000 != 0 || *milli < 0 || milli / 1000 >= list.len {
                return Err(self.error(span, &format!("index {} is outside the list (0 to {})", *milli as f64 / 1000.0, list.len - 1)));
            }
            return Ok((Arg::Int(list.base + milli / 1000), None));
        }
        let value = self.expr(index)?;
        let whole = self.to_engine(value, span)?;
        let slot = self.temp();
        self.emit("store_add", vec![slot.clone(), whole.clone(), Arg::Int(list.base)], span)?;
        Ok((slot, Some(whole)))
    }

    /// `cells[i]`: the element, or 0 when `i` is outside the list (the engine has no exceptions; a write outside
    /// is skipped the same way, so a wrong index can never touch another field's slot).
    fn index_value(&mut self, list_path: &Path, index: &Expr, span: Span) -> Result<Arg, Error> {
        let Some((list, kind, holder)) = self.list_target(list_path)? else {
            return Err(self.error(span, &format!("'{}' is not a list", dotted(list_path))));
        };
        let (slot, whole) = self.element_slot(list, index, span)?;
        let dest = self.temp();
        match whole {
            None => self.emit(&format!("{kind}_get_slot"), vec![dest.clone(), holder, slot], span)?,
            Some(whole) => {
                self.emit("assign", vec![dest.clone(), Arg::Int(0)], span)?;
                self.emit("try_begin", Vec::new(), span)?;
                self.emit("is_between", vec![whole, Arg::Int(0), Arg::Int(list.len)], span)?;
                self.emit(&format!("{kind}_get_slot"), vec![dest.clone(), holder, slot], span)?;
                self.emit("try_end", Vec::new(), span)?;
            }
        }
        Ok(dest)
    }

    /// `cells[i] = v` (and `+=`, `-=`, `*=`, `/=`).
    fn index_set(&mut self, list_path: &Path, index: &Expr, op: AssignOp, value: &Expr, span: Span) -> Result<(), Error> {
        let Some((list, kind, holder)) = self.list_target(list_path)? else {
            return Err(self.error(span, &format!("'{}' is not a list", dotted(list_path))));
        };
        let (slot, whole) = self.element_slot(list, index, span)?;
        let value = self.expr(value)?;
        if let Some(whole) = &whole {
            self.emit("try_begin", Vec::new(), span)?;
            self.emit("is_between", vec![whole.clone(), Arg::Int(0), Arg::Int(list.len)], span)?;
        }
        let target = self.temp();
        if op == AssignOp::Set {
            self.emit_compound(&target, AssignOp::Set, value, span)?;
        } else {
            self.emit(&format!("{kind}_get_slot"), vec![target.clone(), holder.clone(), slot.clone()], span)?;
            self.emit_compound(&target, op, value, span)?;
        }
        self.emit(&format!("{kind}_set_slot"), vec![holder, slot, target], span)?;
        if whole.is_some() {
            self.emit("try_end", Vec::new(), span)?;
        }
        Ok(())
    }

    /// Starts a nested operation block (a condition, a hook body, a script).
    pub fn begin_block(&mut self) {
        self.blocks.push(Vec::new());
    }

    /// Closes the innermost block and gives its operations back.
    pub fn end_block(&mut self) -> Vec<Op> {
        self.blocks.pop().unwrap_or_default()
    }

    /// The value an expression stands for, written into the current block.
    pub fn expr(&mut self, e: &Expr) -> Result<Arg, Error> {
        match e {
            Expr::Number { milli, .. } => Ok(Arg::Int(*milli)),
            // A percent stays the number as written (`150%` → 150): that is the engine's percent unit.
            // `150%` is the number 150 (CORE-v0 §4): the engine's percent fields take it as written.
            Expr::Percent { value, .. } => Ok(Arg::Int(*value * 1000)),
            Expr::Color { rgb, .. } => Ok(Arg::Int(i64::from(*rgb))),
            Expr::Bool { value, .. } => Ok(Arg::Int(i64::from(*value))),
            Expr::Rate { milli, unit, span } => self.rate_amount(*milli, *unit, *span),
            // A duration as a value is an amount of its clock (CORE-v0 §4 "Time"): seconds for mission time
            // (`mission.time + 2 seconds`), hours for game time (`game.current_hours + 1 day`).
            Expr::Duration { milli, unit, .. } => Ok(Arg::Int(match unit.clock() {
                Clock::Mission => milli.saturating_mul(unit.ticks()) / 1_000,
                Clock::Game => milli.saturating_mul(unit.ticks()),
            })),
            Expr::Text { parts, span } => self.text_value(parts, *span),
            Expr::Tuple { span, .. } => Err(self.error(*span, "a tuple is only a range, in `for`")),
            Expr::Path(path) => self.value_path(path),
            Expr::Call(call) => self.call_value(call),
            Expr::Index { list, index, span } => self.index_value(list, index, *span),
            Expr::Unary { neg, not, expr, span } => match (neg, not) {
                (_, true) => self.cond_value(e),
                (true, false) => {
                    let value = self.expr(expr)?;
                    self.arith(Arg::Int(0), "store_sub", value, *span)
                }
                (false, false) => self.expr(expr),
            },
            Expr::Binary { op, left, right, span } => match op {
                BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div => {
                    self.arith_expr(*op, left, right, *span)
                }
                BinOp::Or | BinOp::And | BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt
                | BinOp::Ge => self.cond_value(e),
            },
        }
    }

    /// `player.X` with the player as one object (core council S3): the hero is a body in a mission (`player.agent`),
    /// a troop (`troop.player`) and the main party (`party.main_party`). The word goes to the one aspect that has
    /// it; two aspects with it is an error naming both; none leaves the path as it is (the kit's own `player.*`,
    /// a multiplayer player's). A hand-made `player.*` mechanism word (`player.agent`, `player.name`) stays itself.
    fn player_aspect(&self, path: &Path, arity: Option<usize>, write: bool) -> Result<Option<Path>, Error> {
        let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
        let [first, word] = parts.as_slice() else { return Ok(None) };
        if first != "player" || self.local("player").is_some() {
            return Ok(None);
        }
        let own = format!("player.{word}");
        if self.data.properties.iter().any(|prop| !prop.kit && prop.path.split('(').next() == Some(own.as_str())) {
            return Ok(None);
        }
        let mut found: Vec<Vec<String>> = Vec::new();
        for aspect in &self.data.aspects {
            if aspect.path.is_empty() {
                continue;
            }
            let base = aspect.path.clone();
            if base[0] != "player" && self.record_ref(&base).is_none() {
                continue;
            }
            let mut full = base;
            full.push(word.clone());
            let has = self.field_target(&full).is_some()
                || self.find_property(&full, arity).is_some_and(|hit| {
                    let prop = &self.data.properties[hit.prop];
                    if write { !prop.set.is_empty() } else { arity.is_some() || !prop.get.is_empty() || !prop.cond.is_empty() }
                });
            if has {
                found.push(full);
            }
        }
        match found.len() {
            0 => Ok(None),
            1 => {
                let parts = found.remove(0).into_iter().map(|text| Ident { text, span: path.span }).collect();
                Ok(Some(Path { parts, span: path.span }))
            }
            _ => {
                let options: Vec<String> = found.iter().map(|full| format!("`{}`", full.join("."))).collect();
                Err(self.error(
                    path.span,
                    &format!("`player.{word}` is on more than one side of the player: write {}", options.join(" or ")),
                ))
            }
        }
    }

    /// A call with `player.X(…)` read as the player's aspect (see [`Ctx::player_aspect`]).
    fn player_call(&self, call: &Call) -> Result<Option<Call>, Error> {
        Ok(self
            .player_aspect(&call.callee, Some(call.args.len()), false)?
            .map(|callee| Call { callee, args: call.args.clone(), span: call.span }))
    }

    /// Writes `value` into `place` with `op`, clamping where the place declares a range (CORE-v0 §4).
    pub fn place_set(&mut self, place: &Path, op: AssignOp, value: &Expr) -> Result<(), Error> {
        if let Some(aspect) = self.player_aspect(place, None, true)? {
            return self.place_set(&aspect, op, value);
        }
        let span = place.span;
        let parts: Vec<String> = place.parts.iter().map(|part| part.text.clone()).collect();
        if let Some(troop) = self.text_target(&parts) {
            return self.assign_text(&troop, op, value, span);
        }
        if let Some(global) = self.kit_global(&parts, span)? {
            if op != AssignOp::Set {
                return Err(self.error(span, "a kit global only takes `=` (it holds the engine's whole value)"));
            }
            let value = self.engine_value(value)?;
            return self.emit("assign", vec![global, value], span);
        }
        if let Some(var) = self.var_target(&parts) {
            return self.assign_var(var, op, value, span);
        }
        if let Some((kind, slot, range)) = self.field_target(&parts) {
            let object = self.object_of(place)?;
            return self.assign_field(&kind, slot, range, object, op, value, span);
        }
        if let Some(hit) = self.find_property(&parts, None) {
            let prop = self.data.properties[hit.prop].clone();
            if prop.set.is_empty() {
                return Err(self.error(span, &format!("'{}' cannot be written", prop.path)));
            }
            if op != AssignOp::Set {
                return Err(self.error(span, &format!("'{}' only takes `=`", prop.path)));
            }
            let unit = prop.set_unit.clone().or_else(|| prop.unit.clone());
            if unit.as_deref() == Some("position") {
                let value = self.position_value(value, span)?;
                let subst = Subst { object: Some(place), value: Some(value), args: Vec::new() };
                return self.emit_steps(&prop.set, &subst, span);
            }
            // A value carries its own scale: the engine's own number (a colour, a record's id, a kit constant or
            // global, an object) goes in as it is; only a UW number (thousandths) takes the setter's unit.
            let value = match self.scaled_value(value)? {
                Scaled::Engine(arg) => arg,
                Scaled::Lang(arg) => self.unit_value(arg, unit.as_deref(), span)?,
            };
            let subst = Subst { object: Some(place), value: Some(value), args: Vec::new() };
            return self.emit_steps(&prop.set, &subst, span);
        }
        if let Some((kind, native)) = self.kit_slot_target(&parts) {
            if op != AssignOp::Set {
                return Err(self.error(span, "a kit slot only takes `=` (it holds the engine's whole value)"));
            }
            let object = self.object_of(place)?;
            let value = self.engine_value(value)?;
            return self.emit(&format!("{kind}_set_slot"), vec![object, Arg::Name(native), value], span);
        }
        Err(self.error(span, &format!("unknown place '{}'{}", parts.join("."), self.suggest(&parts))))
    }

    fn finish(mut self) -> Lowered {
        let mut lowered = Lowered::default();
        if !self.agent_init.is_empty() {
            // CORE-v0 §5.2: one `ti_on_agent_spawn` trigger per mission template gives every new agent
            // the start values of the agent fields.
            let agent = Arg::Local(AGENT_LOCAL.to_owned());
            let mut body = vec![Op { name: "store_trigger_param_1".into(), args: vec![agent], neg: false, this_or_next: false }];
            body.append(&mut self.agent_init);
            lowered.mission_triggers.push(crate::MissionTrigger {
                when: crate::TriggerWhen::Event("ti_on_agent_spawn".to_owned()),
                conditions: Vec::new(),
                body,
                target: crate::MissionTarget::WithPlayer,
            });
        }
        let mut frame = std::mem::take(&mut self.frame);
        if let Some((presentation, keep_up)) = self.hud_presentation() {
            // The HUD is started (again) first thing in every frame where it is not up.
            let parts = self.hud.len();
            let per_frame = presentation.on_run.len();
            self.frame_items.insert(0, time::FrameItem {
                file: "(hud)".to_owned(),
                line: 0,
                what: format!("keep prsnt_{} up ({parts} parts; it runs {per_frame} ops per frame itself)", ui::HUD),
                ops: keep_up.len(),
            });
            frame.splice(0..0, keep_up);
            lowered.presentations.push(presentation);
        }
        lowered.presentations.append(&mut self.screen_presentations);
        lowered.menus = std::mem::take(&mut self.own_menus);
        lowered.menu_options = std::mem::take(&mut self.menu_options);
        lowered.dialog_lines = std::mem::take(&mut self.dialog_lines);
        lowered.new_records = std::mem::take(&mut self.new_records);
        lowered.scene_prop_triggers = std::mem::take(&mut self.scene_prop_triggers);
        lowered.mission_triggers.append(&mut self.mission_events);
        time::build(&mut lowered, &self.timed, frame, &self.frame_items, self.mission_clock);
        let declared_lists: Vec<(String, String)> = self
            .field_lists
            .keys()
            .map(|(k, n)| (slot_space(k).to_owned(), n.clone()))
            .chain(self.global_lists.keys().map(|(feature, name)| ("troop".to_owned(), format!("uwlist_{feature}_{name}"))))
            .collect();
        let list_names: Vec<(String, String)> = declared_lists
            .iter()
            .flat_map(|(kind, name)| {
                let mut entries = vec![(kind.clone(), name.clone())];
                let legacy_end = format!("{name}_end");
                let has_new_end = self.lock.get(&format!("{LIST_END_LOCK}{kind}"), name).is_some();
                let is_scalar = self.fields.keys().any(|(fk, fn_)| slot_space(fk) == kind && fn_ == &legacy_end);
                if !has_new_end && !is_scalar && self.lock.get(kind, &legacy_end).is_some() {
                    entries.push((kind.clone(), legacy_end));
                }
                entries
            })
            .collect();
        let mut appended: Vec<(String, i64, String)> = Vec::new();
        for (kind, name, slot) in self.lock.fields() {
            if kind.starts_with(LIST_END_LOCK) {
                continue;
            }
            if let Some(table) = kind.strip_prefix(APPENDED_LOCK) {
                appended.push((table.to_owned(), slot, name.to_owned()));
                let text = self.texts.values().any(|troop| troop.strip_prefix("trp_") == Some(name))
                    || (table == "troops" && name == LIST_STORE && !self.global_lists.is_empty());
                let record = self.new_records.iter().chain(&lowered.new_records).any(|r| r.table == table && r.id == name);
                if !text && !record {
                    lowered.warnings.push(Error {
                        file: "slots.lock".to_owned(),
                        line: 0,
                        message: format!(
                            "'{name}' ({table}) is no longer in the source; its place stays so the records after it keep \
                             their numbers in old saves"
                        ),
                    });
                }
                continue;
            }
            let key = (kind.to_owned(), name.to_owned());
            if !self.fields.contains_key(&key) && !list_names.contains(&key) {
                lowered.warnings.push(Error {
                    file: "slots.lock".to_owned(),
                    line: 0,
                    message: format!(
                        "field '{kind}.{name}' is no longer declared; its slot {slot} stays reserved so old saves \
                         are not read by another field (delete the line only if no saved game uses it)"
                    ),
                });
            }
        }
        appended.sort();
        lowered.appended = appended.into_iter().map(|(table, _, id)| (table, id)).collect();
        lowered.slot_lock = self.lock.clone();
        lowered.menu_appends = std::mem::take(&mut self.menu_appends);
        let mut scripts = std::mem::take(&mut self.scripts);
        scripts.append(&mut lowered.scripts);
        lowered.scripts = scripts;
        if !self.start.is_empty() {
            lowered
                .script_appends
                .push(("game_start".to_owned(), std::mem::take(&mut self.start)));
        }
        lowered
    }

    fn enter(&mut self, file: &File) {
        self.feature = file.feature.clone();
        self.file = file.feature.clone();
        self.locals.clear();
        self.pos_pins.clear();
    }

    fn error(&self, span: Span, message: &str) -> Error {
        Error { file: self.file.clone(), line: span.line, message: message.to_owned() }
    }

    fn emit(&mut self, name: &str, mut args: Vec<Arg>, span: Span) -> Result<(), Error> {
        // An empty quick string (`"@"`) breaks the kit's `quick_strings.txt`: it is saved as a line with no
        // text, the next build step's loader drops that line, and every quick string after it moves down
        // by one, so later texts show their neighbour's words (the phone exam, 2026-11-28). An empty text
        // is an emptied register instead.
        let is_empty = |arg: &Arg| matches!(arg, Arg::Text(t) if t == "@");
        if name == "str_store_string" && args.len() == 2 && is_empty(&args[1]) {
            let reg = args.swap_remove(0);
            return self.emit("str_clear", vec![reg], span);
        }
        if args.iter().any(is_empty) {
            let reg = self.str_reg();
            self.emit("str_clear", vec![reg.clone()], span)?;
            args = args.into_iter().map(|arg| if is_empty(&arg) { reg.clone() } else { arg }).collect();
        }
        // `lt`, `neq`, `le` are not operations of their own: the kit defines them as `neg|ge`,
        // `neg|eq`, `neg|gt` (header_operations.py:444-446), so the atlas has no entry for them.
        let alias = match name {
            "lt" => Some("ge"),
            "neq" => Some("eq"),
            "le" => Some("gt"),
            _ => None,
        };
        if let Some(base) = alias.filter(|_| self.atlas.op(name).is_none()) {
            if self.atlas.op(base).is_none() {
                return Err(self.error(span, &format!("the atlas has no operation '{base}'")));
            }
            self.push(Op { name: base.to_owned(), args, neg: true, this_or_next: false });
            return Ok(());
        }
        if self.atlas.op(name).is_none() {
            return Err(self.error(span, &format!("the atlas has no operation '{name}'")));
        }
        self.push(Op { name: name.to_owned(), args, neg: false, this_or_next: false });
        Ok(())
    }

    fn push(&mut self, op: Op) {
        match self.blocks.last_mut() {
            Some(block) => block.push(op),
            None => self.blocks.push(vec![op]),
        }
    }

    /// True when the operation is a Native condition (it fails the block when it does not hold).
    fn can_fail(&self, op: &Op) -> bool {
        op.name == "call_script" || self.atlas.op(&op.name).is_some_and(|known| known.can_fail)
    }

    /// One above the highest `slot_<kind>_*` constant of the atlas.
    /// The highest slot the kit uses on objects of `kind`, read from the kit's data (A0): every `slot_<family>_*`
    /// constant of the kind's slot space (a town, castle or village is a party: `slot_town_*`, `slot_center_*`, …),
    /// and every range the kit starts with a `slot_<family>_…_begin` constant, up to its `_end` constant or its length:
    /// a `num_<things>` constant of the kit (`num_trade_goods`) or the size of a kit table whose plural name the range
    /// names (`…_with_factions_begin`: one slot per faction). `slot_troop_relations_begin` names no table (one slot per
    /// hero, only on heroes) and is not counted: a `var troop.x` on a lord may still meet it (A0.3 follow-up).
    fn highest_slot(&self, kind: &str) -> i64 {
        let families = slot_families(slot_space(kind));
        let in_family = |name: &str| families.iter().any(|family| name.starts_with(&format!("slot_{family}_")));
        let constant = |name: &str| {
            self.atlas.constants.iter().find(|c| c.name == name).and_then(|c| c.value.as_i64())
        };
        let mut top = self
            .atlas
            .constants
            .iter()
            .filter(|c| in_family(&c.name))
            .filter_map(|c| c.value.as_i64())
            .max()
            .unwrap_or(-1);
        for range in self.atlas.ranges.iter().filter(|r| in_family(&r.name)) {
            let (Some(stem), Some(begin)) = (range.name.strip_suffix("_begin"), range.value.as_i64()) else {
                continue;
            };
            if constant(&format!("{stem}_end")).is_some() {
                continue; // its `_end` is a constant of the family, counted above
            }
            let counted = self
                .atlas
                .constants
                .iter()
                .filter_map(|c| {
                    let things = c.name.strip_prefix("num_")?;
                    let thing = things.strip_suffix('s').unwrap_or(things);
                    (thing.len() > 3 && stem.contains(thing)).then(|| c.value.as_i64()).flatten()
                })
                .max()
                .or_else(|| {
                    self.atlas
                        .tables
                        .iter()
                        .filter(|(table, _)| stem.contains(table.as_str()))
                        .map(|(_, table)| table.entries.len() as i64)
                        .max()
                });
            if let Some(len) = counted {
                top = top.max(begin + len);
            }
        }
        top
    }

    /// A range bound: a number, or a constant that is one.
    fn const_value(&self, e: &Expr) -> Result<i64, Error> {
        match e {
            Expr::Number { milli, .. } => Ok(*milli),
            Expr::Path(path) if path.parts.len() == 1 => {
                let key = (self.feature.clone(), path.parts[0].text.clone());
                match self.consts.get(&key) {
                    Some(Expr::Number { milli, .. }) => Ok(*milli),
                    _ => Err(self.error(path.span, "a range bound must be a number")),
                }
            }
            other => Err(self.error(other.span(), "a range bound must be a number")),
        }
    }

    // ---- declarations -------------------------------------------------------------------------

    /// Collects constants, functions, feature variables and object fields of every file before lowering starts.
    fn declare(&mut self, files: &[File], errors: &mut Vec<Error>) {
        // Constants and user functions first: range bounds and cross-feature calls may name them.
        for file in files {
            for item in &file.items {
                match item {
                    Item::Const { name, value, span } => {
                        let key = (file.feature.clone(), name.text.clone());
                        if self.consts.insert(key, value.clone()).is_some() {
                            errors.push(Error {
                                file: file.feature.clone(),
                                line: span.line,
                                message: format!("constant '{}' is declared twice", name.text),
                            });
                        }
                    }
                    Item::Fn { name, params, ret_kind, body, span, .. } => {
                        if let Some(kind) = ret_kind {
                            self.fn_kinds.insert((file.feature.clone(), name.text.clone()), kind.text.clone());
                        }
                        if params.len() > 15 {
                            errors.push(Error {
                                file: file.feature.clone(),
                                line: span.line,
                                message: format!(
                                    "function '{}' has {} parameters; the engine allows at most 15",
                                    name.text,
                                    params.len()
                                ),
                            });
                        }
                        let key = (file.feature.clone(), name.text.clone());
                        if self.fns.insert(key, (params.len(), block_returns_value(body))).is_some() {
                            errors.push(Error {
                                file: file.feature.clone(),
                                line: span.line,
                                message: format!("function '{}' is declared twice", name.text),
                            });
                        }
                    }
                    Item::NewRecord { kind, id, like, body, span } => {
                        let tag = self
                            .atlas
                            .tables
                            .iter()
                            .find(|(table_name, table)| table.ref_tag.is_some() && singular(table_name) == kind.text)
                            .and_then(|(_, table)| table.ref_tag.clone());
                        // `town`, `castle`, `village` are parties: their reference takes the parties' tag
                        let tag = tag.or_else(|| matches!(kind.text.as_str(), "town" | "castle" | "village").then(|| "p".to_owned()));
                        let table = self
                            .atlas
                            .tables
                            .iter()
                            .find(|(table_name, table)| table.ref_tag.is_some() && singular(table_name) == kind.text)
                            .map(|(table_name, _)| table_name.clone())
                            .or_else(|| matches!(kind.text.as_str(), "town" | "castle" | "village").then(|| "parties".to_owned()));
                        match (tag, table) {
                            (Some(tag), Some(table)) => {
                                self.lock_appended(&table, &id.text);
                                let key = (kind.text.clone(), id.text.clone());
                                if self.new_refs.insert(key, format!("{tag}_{}", id.text)).is_some() {
                                    errors.push(Error {
                                        file: file.feature.clone(),
                                        line: span.line,
                                        message: format!("{} '{}' is made twice", kind.text, id.text),
                                    });
                                }
                                self.new_records.push(crate::NewRecord {
                                    kind: kind.text.clone(),
                                    table,
                                    id: id.text.clone(),
                                    like: like.text.clone(),
                                    body: body.clone(),
                                    origin: format!("{}:{}", file.feature, span.line),
                                });
                            }
                            _ => errors.push(Error {
                                file: file.feature.clone(),
                                line: kind.span.line,
                                message: format!("'{}' is not a kind of record the kit has", kind.text),
                            }),
                        }
                    }
                    Item::Menu { name, span, .. } => {
                        let key = (file.feature.clone(), name.text.clone());
                        let id = format!("mnu_uw_{}_{}", file.feature, name.text);
                        if self.menus.insert(key, id).is_some() {
                            errors.push(Error {
                                file: file.feature.clone(),
                                line: span.line,
                                message: format!("menu '{}' is declared twice", name.text),
                            });
                        }
                    }
                    Item::Screen { name, span, .. } => {
                        let key = (file.feature.clone(), name.text.clone());
                        let id = format!("prsnt_uw_{}_{}", file.feature, name.text);
                        if self.screens.insert(key, id).is_some() {
                            errors.push(Error {
                                file: file.feature.clone(),
                                line: span.line,
                                message: format!("screen '{}' is declared twice", name.text),
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
        // Pre-collect scalar object field identities so list-bound checks recognize scalars declared
        // after a list without altering slot allocation order.
        for file in files {
            for item in &file.items {
                let Item::Var(decl) = item else { continue };
                if decl.cooldown.is_none() && decl.ty.is_none() {
                    if let Some(kind) = &decl.kind {
                        self.declared_scalars
                            .insert((slot_space(&kind.text).to_owned(), decl.name.text.clone()));
                    }
                }
            }
        }
        for file in files {
            self.enter(file);
            for item in &file.items {
                let Item::Var(decl) = item else { continue };
                if decl.cooldown.is_some() {
                    // a cooldown is a design the modder
                    // writes with the clock; the std library (D9) will offer one written in UW.
                    errors.push(Error {
                        file: file.feature.clone(),
                        line: decl.span.line,
                        message: format!(
                            "`cooldown` is not a word of the language: keep a ready time yourself, e.g. `var agent.{n}_until = 0`, start it with `player.agent.{n}_until = mission.time + 2 seconds` and test `mission.time >= player.agent.{n}_until`",
                            n = decl.name.text
                        ),
                    });
                    continue;
                }
                let is_text = match &decl.ty {
                    Some(ty) => ty.name.text == "text" && ty.size.is_none() && ty.of.is_none(),
                    None => matches!(decl.init, Some(Expr::Text { .. })),
                };
                if is_text && decl.kind.is_none() {
                    if let Err(error) = self.declare_text(decl) {
                        errors.push(error);
                    }
                    continue;
                }
                if let Some(ty) = &decl.ty {
                    if let Err(error) = self.declare_list(decl, ty) {
                        errors.push(error);
                    }
                    continue;
                }
                let range = match &decl.range {
                    Some((lo, hi)) => match (self.const_value(lo), self.const_value(hi)) {
                        (Ok(lo), Ok(hi)) => Some((lo, hi)),
                        (Err(error), _) | (_, Err(error)) => {
                            errors.push(error);
                            None
                        }
                    },
                    None => None,
                };
                match &decl.kind {
                    Some(kind) => {
                        let key = (kind.text.clone(), decl.name.text.clone());
                        if let Some(old) = self.fields.get(&key) {
                            errors.push(Error {
                                file: file.feature.clone(),
                                line: decl.span.line,
                                message: format!(
                                    "field '{}.{}' is already declared at {}:{}",
                                    kind.text, decl.name.text, old.file, old.line
                                ),
                            });
                            continue;
                        }
                        if self.field_lists.contains_key(&key) {
                            errors.push(Error {
                                file: file.feature.clone(),
                                line: decl.span.line,
                                message: format!("'{}.{}' is already declared as a list", kind.text, decl.name.text),
                            });
                            continue;
                        }
                        let space = slot_space(&kind.text);
                        let end_table = format!("{LIST_END_LOCK}{space}");
                        let clashes_legacy_end = decl.name.text.strip_suffix("_end").is_some_and(|stem| {
                            self.field_lists.keys().any(|(lk, ln)| slot_space(lk) == space && ln == stem)
                                && self.lock.get(&end_table, stem).is_none()
                                && self.lock.get(space, &decl.name.text).is_some()
                        });
                        if clashes_legacy_end {
                            errors.push(Error {
                                file: file.feature.clone(),
                                line: decl.span.line,
                                message: format!(
                                    "'{}.{}' matches an existing legacy list-end entry in slots.lock; migrate or remove that legacy line first, or pick another name",
                                    kind.text, decl.name.text
                                ),
                            });
                            continue;
                        }
                        let slot = self.slot_for(&kind.text, &decl.name.text);
                        let native_top = self.highest_slot(&kind.text);
                        if slot <= native_top {
                            errors.push(Error {
                                file: file.feature.clone(),
                                line: decl.span.line,
                                message: format!(
                                    "field '{}.{}' has slot {slot} in slots.lock, but the kit uses slots up to {native_top} on every {} \
                                     (its slot_* constants and ranges): this field shares a slot with Native's data. Delete its line \
                                     from slots.lock to give it a free number (old saves lose this field's value)",
                                    kind.text, decl.name.text, kind.text
                                ),
                            });
                            continue;
                        }
                        let field =
                            Field { slot, range, file: file.feature.clone(), line: decl.span.line };
                        self.fields.insert(key, field);
                    }
                    None => {
                        self.globals.insert((file.feature.clone(), decl.name.text.clone()), range);
                    }
                }
            }
        }
    }

    // ---- items --------------------------------------------------------------------------------

    fn item(&mut self, item: &Item) -> Result<(), Error> {
        match item {
            // Constants only stand for their value.
            Item::Const { .. } => Ok(()),
            // Handled by `lower` (`init_var`) and `declare`.
            Item::Var(_) => Ok(()),
            Item::Fn { name, params, param_kinds, body, .. } => self.fn_item(name, params, param_kinds, body),
            Item::On { event, bound, bound_kind, when, body, span } => {
                self.on_item(event, bound, bound_kind, when, body, *span)
            }
            Item::WhileIn { context, body, span } => {
                let name: Vec<&str> = context.parts.iter().map(|part| part.text.as_str()).collect();
                if name != ["mission"] {
                    return Err(self.error(
                        context.span,
                        &format!("`while in {}`: only `while in mission` exists", name.join(".")),
                    ));
                }
                self.continuous_item(None, body, None, "while in mission".to_owned(), *span)
            }
            Item::While { cond, body, otherwise, span } => {
                let what = if otherwise.is_some() { "while … otherwise" } else { "while …" };
                self.continuous_item(Some(cond), body, otherwise.as_ref(), what.to_owned(), *span)
            }
            Item::Every { period, body, span } => self.every_item(period, body, *span),
            Item::Ui { part, name, props, span } => self.ui_item(part, name, props, *span),
            Item::Screen { name, fields, handlers, span } => self.screen_item(name, fields, handlers, *span),
            Item::Menu { name, fields, handlers, options, span } => self.menu_item(name, fields, handlers, options, *span),
            Item::Extend { target, options, span } => self.extend_item(target, options, *span),
            Item::Talk { player, from, to, text, when, body, span } => self.talk_item(*player, from, to, text, when.as_ref(), body, *span),
            Item::NewRecord { .. } => Ok(()), // collected by `declare`; the record layer builds it
        }
    }

    /// `screen NAME { on <event> (o)? { … } }`: one presentation. Each event is the kit's
    /// `ti_on_presentation_<event>`; the bound name gets the event's overlay (`store_trigger_param_1`), and the
    /// event's other values are the kit's `trigger.param_2` …. The screen stays up until the code sets
    /// `presentation.duration = 0`.
    fn screen_item(
        &mut self,
        name: &Ident,
        fields: &[(Ident, Expr)],
        handlers: &[crate::ast::ScreenOn],
        span: Span,
    ) -> Result<(), Error> {
        // The presentation record's own fields, by the kit's names (kit-meta/records/presentations.toml).
        let mut mesh = None;
        let mut flags = Vec::new();
        for (field, value) in fields {
            match field.text.as_str() {
                "background_mesh" => {
                    let reference = match value {
                        Expr::Path(path) => {
                            let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
                            self.record_ref(&parts).filter(|_| parts.first().is_some_and(|kind| kind == "mesh"))
                        }
                        _ => None,
                    };
                    let Some(reference) = reference else {
                        return Err(self.error(value.span(), "`background_mesh` takes one of the kit's meshes: `mesh.load_window`"));
                    };
                    mesh = Some(reference);
                }
                "presentation_flags" => {
                    let items = match value {
                        Expr::Tuple { items, .. } => items.clone(),
                        other => vec![other.clone()],
                    };
                    for item in &items {
                        let native = match item {
                            Expr::Path(path) => kit::kit_constant(&dotted(path)).filter(|native| {
                                native.starts_with("prsntf_") && self.atlas.constant(native).is_some()
                            }),
                            _ => None,
                        };
                        let Some(native) = native else {
                            return Err(self.error(item.span(), "`presentation_flags` takes the kit's `prsntf_*` flags by their easy names: `overlay.flag.read_only`, `(overlay.flag.read_only, overlay.flag.manual_end_only)`"));
                        };
                        flags.push(native.to_owned());
                    }
                }
                other => {
                    return Err(self.error(
                        field.span,
                        &format!("a screen has no field '{other}'; the kit's presentation fields are `presentation_flags` and `background_mesh`"),
                    ))
                }
            }
        }
        let mut on_load = Vec::new();
        let mut on_run = Vec::new();
        let mut others: Vec<(String, Vec<Op>)> = Vec::new();
        let mut seen = Vec::new();
        for handler in handlers {
            let event = dotted(&handler.event);
            let trigger = format!("ti_on_presentation_{event}");
            if self.atlas.constant(&trigger).is_none() {
                let known: Vec<String> = self
                    .atlas
                    .constants
                    .iter()
                    .filter_map(|c| c.name.strip_prefix("ti_on_presentation_").map(str::to_owned))
                    .collect();
                return Err(self.error(
                    handler.event.span,
                    &format!("a screen has no event '{event}'; the kit's are: {}", known.join(", ")),
                ));
            }
            if seen.contains(&event) {
                return Err(self.error(handler.span, &format!("`on {event}` is written twice in this screen")));
            }
            seen.push(event.clone());
            self.begin_block();
            self.locals.push(BTreeMap::new());
            let mut result = Ok(());
            if event == "load" {
                result = self.emit("presentation_set_duration", vec![Arg::Int(999_999)], handler.span);
            }
            if let (Some(bound), true) = (&handler.bound, result.is_ok()) {
                let local = format!(":{}", bound.text);
                result = self.emit("store_trigger_param_1", vec![Arg::Local(local.clone())], bound.span);
                self.declare_local(&bound.text, &local, Some("ui".to_owned()));
            }
            if result.is_ok() {
                result = self.stmts(&handler.body);
            }
            self.locals.pop();
            let ops = self.end_block();
            result?;
            match event.as_str() {
                "load" => on_load = ops,
                "run" => on_run = ops,
                _ => others.push((trigger, ops)),
            }
        }
        if on_load.is_empty() {
            self.begin_block();
            let result = self.emit("presentation_set_duration", vec![Arg::Int(999_999)], span);
            on_load = self.end_block();
            result?;
        }
        self.screen_presentations.push(crate::Presentation {
            name: format!("uw_{}_{}", self.feature, name.text),
            flags,
            mesh,
            on_load,
            on_run,
            others,
        });
        Ok(())
    }

    /// `menu NAME { text = "…" on enter { … } option … }` → a new `game_menus` record.
    fn menu_item(
        &mut self,
        name: &Ident,
        fields: &[(Ident, Expr)],
        handlers: &[crate::ast::ScreenOn],
        options: &[crate::ast::MenuOption],
        span: Span,
    ) -> Result<(), Error> {
        let mut text_expr = None;
        for (field, value) in fields {
            match field.text.as_str() {
                "text" => text_expr = Some(value),
                other => {
                    return Err(self.error(field.span, &format!("a menu has no field '{other}'; it has `text`, `on enter` and `option`s")))
                }
            }
        }
        let Some(text_expr) = text_expr else {
            return Err(self.error(span, "a menu needs its text: `text = \"You make camp.\"`"));
        };
        let mut enter_body: Option<&crate::ast::ScreenOn> = None;
        for handler in handlers {
            if dotted(&handler.event) != "enter" || handler.bound.is_some() {
                return Err(self.error(handler.event.span, "a menu has one event, `on enter { … }`: it runs each time the menu opens"));
            }
            if enter_body.replace(handler).is_some() {
                return Err(self.error(handler.span, "`on enter` is written twice in this menu"));
            }
        }
        // The enter block: the modder's code first (it may change what the text shows), then the text's holes.
        self.begin_block();
        self.locals.push(BTreeMap::new());
        let result = match enter_body {
            Some(handler) => self.stmts(&handler.body),
            None => Ok(()),
        };
        let text = match result {
            Ok(()) => self.record_text(text_expr),
            Err(error) => Err(error),
        };
        self.locals.pop();
        let enter = self.end_block();
        let text = text?;
        let options = self.menu_options_of(options)?;
        self.own_menus.push(crate::Menu { name: format!("uw_{}_{}", self.feature, name.text), text, enter, options });
        Ok(())
    }

    /// `talk start -> lord_start "Ah, my friend!" when … { … }`: a dialog line. Its text's holes and `when` go into the
    /// line's condition (the kit shows the line only while it holds), the block into its consequence.
    #[allow(clippy::too_many_arguments)]
    fn talk_item(
        &mut self,
        player: bool,
        from: &Ident,
        to: &Ident,
        text: &Expr,
        when: Option<&Expr>,
        body: &Block,
        span: Span,
    ) -> Result<(), Error> {
        self.begin_block();
        self.locals.push(BTreeMap::new());
        let result = match when {
            Some(when) => self.cond(when),
            None => Ok(()),
        };
        let shown = match result {
            Ok(()) => self.record_text(text),
            Err(error) => Err(error),
        };
        self.locals.pop();
        let condition = self.end_block();
        let shown = shown?;
        self.begin_block();
        self.locals.push(BTreeMap::new());
        let result = self.stmts(body);
        self.locals.pop();
        let consequence = self.end_block();
        result?;
        self.dialog_lines.push(crate::DialogLine {
            player,
            from: from.text.clone(),
            to: to.text.clone(),
            text: shown,
            condition,
            consequence,
            origin: format!("{}:{}", self.file, span.line),
        });
        Ok(())
    }

    /// `extend menu.camp { option … }`: options appended to a kit menu.
    fn extend_item(&mut self, target: &Path, options: &[crate::ast::MenuOption], span: Span) -> Result<(), Error> {
        let parts: Vec<String> = target.parts.iter().map(|part| part.text.clone()).collect();
        let [kind, menu] = parts.as_slice() else {
            return Err(self.error(target.span, "`extend` takes a kit menu: `extend menu.camp { option … }`"));
        };
        if kind != "menu" {
            return Err(self.error(target.span, &format!("only menus can be extended yet (`extend menu.<name>`), not '{kind}'")));
        }
        if self.record_ref(&parts).is_none() {
            return Err(self.error(target.span, &format!("the kit has no menu '{menu}'")));
        }
        if options.is_empty() {
            return Err(self.error(span, "`extend` needs at least one `option`"));
        }
        for option in self.menu_options_of(options)? {
            self.menu_options.push((menu.clone(), option));
        }
        Ok(())
    }

    /// The options of a menu block: the text's holes and `when` go into the option's condition, the block into its
    /// consequence. Ids get the feature's prefix so two features never share one (`mno_uw_<feature>_<id>`).
    fn menu_options_of(&mut self, options: &[crate::ast::MenuOption]) -> Result<Vec<crate::MenuOpt>, Error> {
        let mut out: Vec<crate::MenuOpt> = Vec::new();
        for option in options {
            let id = format!("uw_{}_{}", self.feature, option.id.text);
            if out.iter().any(|o| o.id == id) {
                return Err(self.error(option.id.span, &format!("option '{}' is written twice here", option.id.text)));
            }
            self.begin_block();
            self.locals.push(BTreeMap::new());
            let mut result = match &option.when {
                Some(when) => self.cond(when),
                None => Ok(()),
            };
            let text = match result {
                Ok(()) => self.record_text(&option.text),
                Err(error) => Err(error),
            };
            self.locals.pop();
            let condition = self.end_block();
            let text = text?;
            self.begin_block();
            self.locals.push(BTreeMap::new());
            result = self.stmts(&option.body);
            self.locals.pop();
            let consequence = self.end_block();
            result?;
            out.push(crate::MenuOpt { id, text, condition, consequence });
        }
        Ok(out)
    }

    /// A text written into a record field (a menu's or an option's text): the engine fills its `{reg}`/`{s}` holes
    /// when it shows it, so the operations that fill them are emitted into the current block. Never empty: the kit
    /// writes a record text as one word, and an empty one would break the file.
    fn record_text(&mut self, expr: &Expr) -> Result<String, Error> {
        let span = expr.span();
        if !matches!(expr, Expr::Text { .. }) {
            return Err(self.error(span, "a menu text is written in quotes: `\"Rest for {hours} hours\"`"));
        }
        match self.expr(expr)? {
            Arg::Text(text) => {
                let text = text.strip_prefix('@').unwrap_or(&text).to_owned();
                if text.trim().is_empty() {
                    return Err(self.error(span, "a menu text cannot be empty"));
                }
                Ok(text)
            }
            Arg::Name(reg) if is_str_reg(&reg) => Ok(format!("{{{reg}}}")),
            _ => Err(self.error(span, "a menu text is written in quotes")),
        }
    }

    /// `var agent.stamina = 100`: the start value written into the spawned agent's slot, clamped.
    fn init_field(&mut self, kind: &Ident, decl: &VarDecl) -> Result<(), Error> {
        if kind.text != "agent" {
            return Err(self.error(
                decl.span,
                &format!(
                    "a start value for `{}` fields is not built yet (agent fields get theirs when the agent                      spawns); leave it out, a new field starts at 0",
                    kind.text
                ),
            ));
        }
        let Some(init) = &decl.init else { return Ok(()) };
        let key = (kind.text.clone(), decl.name.text.clone());
        let Some(field) = self.fields.get(&key) else { return Ok(()) };
        let (slot, range) = (field.slot, field.range);
        self.begin_block();
        let result = (|| -> Result<(), Error> {
            let value = self.expr(init)?;
            let target = self.temp();
            self.emit("assign", vec![target.clone(), value], decl.span)?;
            self.clamp(&target, range, decl.span)?;
            self.emit("agent_set_slot", vec![Arg::Local(AGENT_LOCAL.to_owned()), Arg::Int(slot), target], decl.span)
        })();
        let ops = self.end_block();
        result?;
        self.agent_init.extend(ops);
        Ok(())
    }

    /// `var x = 5` at game start: the UW global gets its declared value, clamped to its range.
    fn init_var(&mut self, decl: &VarDecl) -> Result<(), Error> {
        self.begin_block();
        let result = self.init_var_ops(decl);
        let ops = self.end_block();
        self.start.extend(ops);
        result
    }

    fn init_var_ops(&mut self, decl: &VarDecl) -> Result<(), Error> {
        let name = Self::global_for(&self.feature, &decl.name.text);
        let target = Arg::Global(name);
        if let Some(init) = &decl.init {
            let value = self.expr(init)?;
            self.emit("assign", vec![target.clone(), value], decl.span)?;
        }
        let key = (self.feature.clone(), decl.name.text.clone());
        let range = self.globals.get(&key).copied().flatten();
        self.clamp(&target, range, decl.span)
    }

    fn fn_item(
        &mut self,
        name: &Ident,
        params: &[Ident],
        param_kinds: &[Option<Ident>],
        body: &Block,
    ) -> Result<(), Error> {
        let script = format!("uw_{}_{}", self.feature, name.text);
        for kind in param_kinds.iter().flatten() {
            if !self.is_kind(&kind.text) {
                return Err(self.error(kind.span, &format!("'{}' is not a kind of object (agent, troop, party, item, …)", kind.text)));
            }
        }
        self.begin_block();
        self.locals.push(BTreeMap::new());
        let mut result = Ok(());
        for (index, param) in params.iter().enumerate() {
            let local = format!(":{}", param.text);
            let kind = param_kinds.get(index).cloned().flatten().map(|kind| kind.text);
            self.declare_local(&param.text, &local, kind);
            // (store_script_param,<destination>,<script_param_no>)
            result = self.emit(
                "store_script_param",
                vec![Arg::Local(local), Arg::Int(index as i64 + 1)],
                param.span,
            );
            if result.is_err() {
                break;
            }
        }
        if result.is_ok() {
            result = self.stmts(body);
        }
        self.locals.pop();
        let ops = self.end_block();
        result?;
        self.scripts.push((script, ops));
        Ok(())
    }

    fn on_item(
        &mut self,
        event: &Path,
        bound: &Option<Ident>,
        bound_kind: &Option<Ident>,
        when: &Option<Expr>,
        body: &Block,
        span: Span,
    ) -> Result<(), Error> {
        let name: Vec<&str> = event.parts.iter().map(|part| part.text.as_str()).collect();
        if let ["mission", trigger] = name.as_slice() {
            if trigger.starts_with("scene_prop_") {
                return Err(self.error(
                    event.span,
                    &format!("the kit runs `ti_on_{trigger}` only in a scene prop's own triggers: write `on scene_prop.<name>.{}`", trigger.trim_start_matches("scene_prop_")),
                ));
            }
            return self.mission_event_item(trigger, event, bound.as_ref(), bound_kind.as_ref(), when.as_ref(), body, span);
        }
        if let ["scene_prop", prop, trigger] = name.as_slice() {
            return self.scene_prop_event_item(prop, trigger, event, bound.as_ref(), bound_kind.as_ref(), when.as_ref(), body);
        }
        if bound_kind.is_some() {
            return Err(self.error(span, "only a mission event's bound name takes a kind (`on mission.agent_hit(a: agent)`)"));
        }
        if let ["key", edge @ ("pressed" | "released")] = name.as_slice() {
            let pressed = *edge == "pressed";
            return self.key_item(pressed, event, bound.as_ref(), when.as_ref(), body, span);
        }
        if let ["menu", menu, "enter"] = name.as_slice() {
            return self.menu_enter_item(menu, event, bound.as_ref(), when.as_ref(), body, span);
        }
        if name != ["game", "start"] {
            return Err(self.error(
                event.span,
                &format!("`on {}` is not lowered yet", name.join(".")),
            ));
        }
        if bound.is_some() {
            return Err(self.error(span, "`on game.start` takes no bound object"));
        }
        if !self.atlas.is_hook("game_start") {
            return Err(self.error(event.span, "the atlas has no `game_start` hook"));
        }
        self.begin_block();
        let mut result = Ok(());
        if let Some(condition) = when {
            result = self.cond(condition);
        }
        if result.is_ok() {
            result = self.block(body);
        }
        let ops = self.end_block();
        result?;
        self.start.extend(ops);
        Ok(())
    }

    /// `on mission.<event> (a: kind)? (when …)? { … }`: a trigger of every mission with the player, on the kit's
    /// `ti_on_<event>` (or `ti_<event>`: `mission.before_mission_start`). One rule for all of the kit's mission
    /// events (`agent_hit`, `agent_killed_or_wounded`, `item_picked_up`, …), none named by hand. The bound name
    /// gets the event's first value (`store_trigger_param_1`), typed with the written kind; the others are the
    /// kit's `trigger.param_2` …, and `game.trigger_result = v` answers events that take one.
    #[allow(clippy::too_many_arguments)]
    fn mission_event_item(
        &mut self,
        trigger: &str,
        event: &Path,
        bound: Option<&Ident>,
        bound_kind: Option<&Ident>,
        when: Option<&Expr>,
        body: &Block,
        _span: Span,
    ) -> Result<(), Error> {
        let constant = [format!("ti_on_{trigger}"), format!("ti_{trigger}")]
            .into_iter()
            .find(|name| self.atlas.constant(name).is_some() && !name.starts_with("ti_on_presentation_"));
        let Some(constant) = constant else {
            return Err(self.error(
                event.span,
                &format!("the kit has no mission event `ti_on_{trigger}`; `on mission.<event>` takes the kit's `ti_on_*` names without `ti_on_`"),
            ));
        };
        if let Some(kind) = bound_kind {
            if !self.is_kind(&kind.text) {
                return Err(self.error(kind.span, &format!("'{}' is not a kind of object", kind.text)));
            }
        }
        // The `when` goes into the trigger's conditions: when it fails the trigger does not fire at all, so the
        // engine does what it does without it (an `escape_pressed` with a failing `when` leaves Esc to the game).
        // Conditions and body run apart in the engine, so each reads the event's value itself.
        let mut conditions = Vec::new();
        let mut result = Ok(());
        for part in 0..2 {
            if part == 0 && when.is_none() {
                continue;
            }
            self.begin_block();
            self.locals.push(BTreeMap::new());
            if let Some(bound) = bound {
                let local = format!(":{}", bound.text);
                result = self.emit("store_trigger_param_1", vec![Arg::Local(local.clone())], bound.span);
                self.declare_local(&bound.text, &local, bound_kind.map(|kind| kind.text.clone()));
            }
            if result.is_ok() {
                result = match (part, when) {
                    (0, Some(condition)) => self.cond(condition),
                    _ => self.stmts(body),
                };
            }
            self.locals.pop();
            let ops = self.end_block();
            result.clone()?;
            if part == 0 {
                conditions = ops;
            } else {
                self.mission_events.push(crate::MissionTrigger {
                    when: crate::TriggerWhen::Event(constant.clone()),
                    conditions: std::mem::take(&mut conditions),
                    body: ops,
                    target: crate::MissionTarget::WithPlayer,
                });
            }
        }
        Ok(())
    }

    /// `on scene_prop.<name>.<event>(p: prop_instance) (when …)? { … }`: a trigger in the scene prop record's own list
    /// (`ti_on_scene_prop_<event>`; the kit runs those nowhere else). The bound name gets the event's first value
    /// (for `hit`, `init`, `destroy` the prop instance; for `use` the agent): its kind is the one written. A scene
    /// prop trigger has no condition block, so `when` opens the body.
    #[allow(clippy::too_many_arguments)]
    fn scene_prop_event_item(
        &mut self,
        prop: &str,
        trigger: &str,
        event: &Path,
        bound: Option<&Ident>,
        bound_kind: Option<&Ident>,
        when: Option<&Expr>,
        body: &Block,
    ) -> Result<(), Error> {
        let constant = format!("ti_on_scene_prop_{trigger}");
        if self.atlas.constant(&constant).is_none() {
            return Err(self.error(event.span, &format!("the kit has no scene prop event `{constant}`")));
        }
        let Some(reference) = self.record_ref(&["scene_prop".to_owned(), prop.to_owned()]) else {
            return Err(self.error(event.span, &format!("the kit has no scene prop '{prop}' (nor does this project make one)")));
        };
        if let Some(kind) = bound_kind {
            if !self.is_kind(&kind.text) {
                return Err(self.error(kind.span, &format!("'{}' is not a kind of object", kind.text)));
            }
        }
        self.begin_block();
        self.locals.push(BTreeMap::new());
        let mut result = Ok(());
        if let Some(bound) = bound {
            let local = format!(":{}", bound.text);
            result = self.emit("store_trigger_param_1", vec![Arg::Local(local.clone())], bound.span);
            self.declare_local(&bound.text, &local, bound_kind.map(|kind| kind.text.clone()));
        }
        if let (Ok(()), Some(condition)) = (&result, when) {
            result = self.cond(condition);
        }
        if result.is_ok() {
            result = self.stmts(body);
        }
        self.locals.pop();
        let ops = self.end_block();
        result?;
        let name = reference.strip_prefix("spr_").unwrap_or(&reference).to_owned();
        self.scene_prop_triggers.push((name, constant, ops));
        Ok(())
    }

    /// `on menu.start_game_0.enter { … }`: the block runs whenever the kit's menu opens, after the menu's own
    /// enter operations (CORE-v0 §4 "Kit things"). The menu is the kit's: its name comes from the atlas.
    fn menu_enter_item(
        &mut self,
        menu: &str,
        event: &Path,
        bound: Option<&Ident>,
        when: Option<&Expr>,
        body: &Block,
        span: Span,
    ) -> Result<(), Error> {
        if bound.is_some() {
            return Err(self.error(span, "`on menu.<name>.enter` takes no bound object"));
        }
        if self.record_ref(&["menu".to_owned(), menu.to_owned()]).is_none() {
            return Err(self.error(event.span, &format!("the kit has no menu '{menu}'")));
        }
        self.begin_block();
        let mut result = Ok(());
        if let Some(condition) = when {
            result = self.cond(condition);
        }
        if result.is_ok() {
            result = self.block(body);
        }
        let ops = self.end_block();
        result?;
        match self.menu_appends.iter_mut().find(|(name, _)| name == menu) {
            Some((_, list)) => list.extend(ops),
            None => self.menu_appends.push((menu.to_owned(), ops)),
        }
        Ok(())
    }

    /// A thing of the kit named by its kind and its name in the kit (`party.town_6` → `p_town_6`,
    /// `menu.start_game_0` → `mnu_start_game_0`): the reference operations take.
    /// The kind is the singular of the atlas table (`parties` → `party`); names are never invented, the atlas
    /// must have the entry.
    fn record_ref(&self, parts: &[String]) -> Option<String> {
        let [kind, name] = parts else { return None };
        for (table_name, table) in &self.atlas.tables {
            let Some(tag) = &table.ref_tag else { continue };
            if singular(table_name) != *kind {
                continue;
            }
            let reference = format!("{tag}_{name}");
            return match self.atlas.resolve_ref(&reference) {
                Some((found, _)) if found == table_name => Some(reference),
                _ => self.new_refs.get(&(kind.clone(), name.clone())).cloned(),
            };
        }
        // a new town/castle/village is a party
        self.new_refs.get(&(kind.clone(), name.clone())).cloned()
    }

    // ---- time (CORE-v0 §4 "Time") -------------------------------------------------------------

    /// A `while` block: one `try_begin … try_end` inside the mission dispatcher, so a failing condition
    /// never stops another feature.
    fn continuous_item(
        &mut self,
        cond: Option<&Expr>,
        body: &Block,
        otherwise: Option<&Block>,
        what: String,
        span: Span,
    ) -> Result<(), Error> {
        self.begin_block();
        let was = std::mem::replace(&mut self.continuous, true);
        let result = self.continuous_ops(cond, body, otherwise, span);
        self.continuous = was;
        let ops = self.end_block();
        result?;
        self.frame_items.push(time::FrameItem { file: self.file.clone(), line: span.line, what, ops: ops.len() });
        self.frame.extend(ops);
        Ok(())
    }

    fn continuous_ops(
        &mut self,
        cond: Option<&Expr>,
        body: &Block,
        otherwise: Option<&Block>,
        span: Span,
    ) -> Result<(), Error> {
        self.emit("try_begin", Vec::new(), span)?;
        if let Some(cond) = cond {
            self.cond(cond)?;
        }
        self.guarded_body(body, otherwise.is_some(), span)?;
        if let Some(otherwise) = otherwise {
            self.emit("else_try", Vec::new(), span)?;
            self.block(otherwise)?;
        }
        self.emit("try_end", Vec::new(), span)
    }

    /// The `then` part of a block that has an `else`/`otherwise`: in the engine any operation of it that fails also
    /// jumps to `else_try`, so it gets a `try_begin … try_end` of its own and only the condition decides the branch.
    fn guarded_body(&mut self, body: &Block, has_else: bool, span: Span) -> Result<(), Error> {
        if !has_else {
            return self.block(body);
        }
        self.emit("try_begin", Vec::new(), span)?;
        self.block(body)?;
        self.emit("try_end", Vec::new(), span)
    }

    /// Lowers a block that runs later from a dispatcher: its own scope (no outer `let`), not continuous.
    fn detached_block(&mut self, body: &Block) -> Result<Vec<Op>, Error> {
        self.begin_block();
        let locals = std::mem::take(&mut self.locals);
        let was = std::mem::replace(&mut self.continuous, false);
        let depth = std::mem::replace(&mut self.stmts_depth, 0); // its own outermost block (early `return`)
        let result = self.block(body);
        self.stmts_depth = depth;
        self.continuous = was;
        self.locals = locals;
        let ops = self.end_block();
        result.map(|()| ops)
    }

    fn every_item(&mut self, period: &Expr, body: &Block, span: Span) -> Result<(), Error> {
        let (clock, ticks, text) = self.duration_ticks(period, "every")?;
        let count = self.every_count.entry(self.feature.clone()).or_default();
        let global = format!("$uw_{}_every{}", self.feature, count);
        *count += 1;
        let body = self.detached_block(body)?;
        self.timed.push(time::Timed {
            clock,
            kind: time::TimedKind::Every { period: ticks },
            global,
            body,
            file: self.file.clone(),
            line: span.line,
            what: format!("every {text}"),
        });
        Ok(())
    }

    /// `after 3 days (as NAME) { … }`: here the due time is written; the block runs from the dispatcher.
    fn after_stmt(&mut self, delay: &Expr, name: Option<&Ident>, body: &Block, span: Span) -> Result<(), Error> {
        if self.continuous {
            return Err(self.error(
                span,
                "`after` inside a continuous block would start again on every frame and never run; \
                 use a cooldown or `every`",
            ));
        }
        let (clock, ticks, text) = self.duration_ticks(delay, "after")?;
        let (global, what) = match name {
            Some(name) => {
                let key = (self.feature.clone(), name.text.clone());
                if let Some(line) = self.after_names.get(&key) {
                    return Err(self.error(
                        name.span,
                        &format!("`after … as {}` is already used at line {line} of this feature", name.text),
                    ));
                }
                self.after_names.insert(key, span.line);
                (format!("$uw_{}_after_{}", self.feature, name.text), format!("after {text} as {}", name.text))
            }
            None => {
                let count = self.after_count.entry(self.feature.clone()).or_default();
                let global = format!("$uw_{}_after{}", self.feature, count);
                *count += 1;
                (global, format!("after {text}"))
            }
        };
        let now = self.clock_now(clock, span)?;
        let due = Arg::Global(global.clone());
        self.emit("store_add", vec![due.clone(), now, Arg::Int(ticks)], span)?;
        // 0 means "nothing pending", so a due time is never 0.
        self.emit("val_max", vec![due, Arg::Int(1)], span)?;
        let body = self.detached_block(body)?;
        self.timed.push(time::Timed {
            clock,
            kind: time::TimedKind::After,
            global,
            body,
            file: self.file.clone(),
            line: span.line,
            what,
        });
        Ok(())
    }

    /// A duration as (clock, ticks, text): `6 hours` → (game, 6), `0.5 seconds` → (mission, 500 ms).
    /// A constant naming a duration works too.
    fn duration_ticks(&mut self, e: &Expr, what: &str) -> Result<(Clock, i64, String), Error> {
        let needs = format!("`{what}` needs a duration such as `6 hours` or `0.5 seconds`");
        let (milli, unit, span) = match e {
            Expr::Duration { milli, unit, span } => (*milli, *unit, *span),
            Expr::Path(path) if path.parts.len() == 1 => {
                let key = (self.feature.clone(), path.parts[0].text.clone());
                match self.consts.get(&key) {
                    Some(Expr::Duration { milli, unit, .. }) => (*milli, *unit, path.span),
                    _ => return Err(self.error(path.span, &needs)),
                }
            }
            other => return Err(self.error(other.span(), &needs)),
        };
        let scaled = milli.saturating_mul(unit.ticks());
        let text = format!("{} {}", milli as f64 / 1000.0, unit.word());
        if scaled % 1000 != 0 || scaled < 1000 {
            let message = match unit.clock() {
                Clock::Game => format!(
                    "game time moves in whole hours: `{what} {text}` is not possible (hours, days and weeks \
                     are campaign time; seconds and minutes are mission time)"
                ),
                Clock::Mission => format!("`{what} {text}` is shorter than a millisecond"),
            };
            return Err(self.error(span, &message));
        }
        Ok((unit.clock(), scaled / 1000, text))
    }

    /// The clock's current value: game hours (`store_current_hours`) or mission milliseconds (`$uw_clock_ms`).
    fn clock_now(&mut self, clock: Clock, span: Span) -> Result<Arg, Error> {
        match clock {
            Clock::Mission => {
                self.mission_clock = true;
                Ok(Arg::Global(time::CLOCK_MS.to_owned()))
            }
            Clock::Game => {
                let now = self.temp();
                self.emit("store_current_hours", vec![now.clone()], span)?;
                Ok(now)
            }
        }
    }

    /// `15 per second` inside a continuous block: the amount for this frame, in thousandths.
    fn rate_amount(&mut self, milli: i64, unit: RateUnit, span: Span) -> Result<Arg, Error> {
        if !self.continuous {
            return Err(self.error(
                span,
                "a rate (`15 per second`) only makes sense in a continuous block (`while …`), where time \
                 passes between runs; in `every`/`after` write the amount for one run",
            ));
        }
        let per = match unit {
            RateUnit::Second => 1_000,
            RateUnit::Minute => 60_000,
            RateUnit::Hour => 3_600_000,
        };
        let amount = self.temp();
        self.emit(
            "store_mul",
            vec![amount.clone(), Arg::Int(milli), Arg::Local(time::FRAME_MS.to_owned())],
            span,
        )?;
        self.emit("val_div", vec![amount.clone(), Arg::Int(per)], span)?;
        Ok(amount)
    }

    // ---- keys (CORE-v0 §4 "Keys") -------------------------------------------------------------

    /// `on key.pressed(q) { … }` / `on key.released(q) { … }`: runs in the mission dispatcher on the frame
    /// the key goes down (the engine's own edge: `key_clicked`) or comes up (the dispatcher keeps the key's
    /// state of the previous frame in a global). A name the kit has as `key_<name>` is a keyboard key;
    /// otherwise `gk_<name>` is a game control the player can rebind (`kick`, `jump`, …).
    fn key_item(
        &mut self,
        pressed: bool,
        event: &Path,
        key: Option<&Ident>,
        when: Option<&Expr>,
        body: &Block,
        span: Span,
    ) -> Result<(), Error> {
        let edge = if pressed { "pressed" } else { "released" };
        let Some(key) = key else {
            return Err(self.error(event.span, &format!("`on key.{edge}` needs the key: `on key.{edge}(q)`")));
        };
        let (family, name) = self.resolve_key(key)?;
        let what = format!("on key.{edge}({})", key.text);
        self.begin_block();
        let was = std::mem::replace(&mut self.continuous, false);
        let locals = std::mem::take(&mut self.locals);
        let result = (|| -> Result<(), Error> {
            if pressed {
                self.emit("try_begin", Vec::new(), span)?;
                self.key_cond(family, "pressed", &name, span)?;
            } else {
                let count = self.key_count.entry(self.feature.clone()).or_default();
                let previous = Arg::Global(format!("$uw_{}_key{}", self.feature, count));
                *count += 1;
                let down = self.temp();
                self.emit("assign", vec![down.clone(), Arg::Int(0)], span)?;
                self.emit("try_begin", Vec::new(), span)?;
                self.key_cond(family, "held", &name, span)?;
                self.emit("assign", vec![down.clone(), Arg::Int(1)], span)?;
                self.emit("try_end", Vec::new(), span)?;
                // Remember this frame's state before the body, so a failing body cannot skip it.
                let was_down = self.temp();
                self.emit("assign", vec![was_down.clone(), previous.clone()], span)?;
                self.emit("assign", vec![previous, down.clone()], span)?;
                self.emit("try_begin", Vec::new(), span)?;
                self.emit("eq", vec![was_down, Arg::Int(1)], span)?;
                self.emit("eq", vec![down, Arg::Int(0)], span)?;
            }
            if let Some(condition) = when {
                self.cond(condition)?;
            }
            self.block(body)?;
            self.emit("try_end", Vec::new(), span)
        })();
        self.locals = locals;
        self.continuous = was;
        let ops = self.end_block();
        result?;
        self.frame_items.push(time::FrameItem { file: self.file.clone(), line: span.line, what, ops: ops.len() });
        self.frame.extend(ops);
        Ok(())
    }

    /// A key name → (`key` or `control`, the name as the kit spells it). Spellings from the `key.held`
    /// property's aliases (`alt` → `left_alt`) are accepted.
    fn resolve_key(&self, key: &Ident) -> Result<(&'static str, String), Error> {
        let mut name = key.text.clone();
        if let Some(prop) = self.data.properties.iter().find(|p| p.path.starts_with("key.held(")) {
            if let Some(alias) = prop.aliases.get(&name) {
                name = alias.clone();
            }
        }
        if self.atlas.constant(&format!("key_{name}")).is_some() {
            return Ok(("key", name));
        }
        if self.atlas.constant(&format!("gk_{name}")).is_some() {
            return Ok(("control", name));
        }
        Err(self.error(
            key.span,
            &format!("unknown key `{}`: the kit has neither `key_{name}` nor `gk_{name}`", key.text),
        ))
    }

    /// The condition of the `<family>.<edge>({…})` property (kit-meta/core/properties.toml) for one key.
    fn key_cond(&mut self, family: &str, edge: &str, name: &str, span: Span) -> Result<(), Error> {
        let prefix = format!("{family}.{edge}(");
        let Some(prop) = self.data.properties.iter().find(|p| p.path.starts_with(&prefix)).cloned() else {
            return Err(self.error(span, &format!("properties.toml has no `{prefix}…)` entry")));
        };
        let placeholder = placeholders(&prop.path).into_iter().next().unwrap_or_default();
        let subst = Subst { object: None, value: None, args: vec![(placeholder, SubArg::Name(name.to_owned()))] };
        self.emit_steps(&prop.cond, &subst, span)
    }

    /// A constant's expression (`BAR_COLOR` → `#3FA34D`); any other expression as it is.
    fn resolve_const(&self, e: &Expr) -> Expr {
        if let Expr::Path(path) = e {
            if path.parts.len() == 1 {
                let key = (self.feature.clone(), path.parts[0].text.clone());
                if let Some(value) = self.consts.get(&key) {
                    return value.clone();
                }
            }
        }
        e.clone()
    }

    // ---- statements ---------------------------------------------------------------------------

    fn stmts(&mut self, body: &Block) -> Result<(), Error> {
        self.stmts_depth += 1;
        let result = self.stmts_guarded(body);
        self.stmts_depth -= 1;
        result
    }

    /// The statements of one block. A statement with a `return` inside it (in an `if` or a `for`) can stop the
    /// function early: Native scripts cannot stop, so `return` sets `RET_FLAG` and every later statement of this
    /// block runs only while the flag is 0 (CORE-v0 §3 `return`; found in the flagship mod: `if gold < bet { …
    /// return }` went on to play the bet). A `return` that ends the outermost block needs none of this.
    fn stmts_guarded(&mut self, body: &Block) -> Result<(), Error> {
        let mut guards = 0usize;
        let result = self.stmts_inner(body, &mut guards);
        for _ in 0..guards {
            self.emit("try_end", Vec::new(), Span::default())?;
        }
        result
    }

    fn stmts_inner(&mut self, body: &Block, guards: &mut usize) -> Result<(), Error> {
        for (index, stmt) in body.iter().enumerate() {
            let early = stmt_returns_inside(stmt);
            if early && self.stmts_depth == 1 && *guards == 0 {
                // the flag starts at 0 in this run of the outermost block
                self.emit("assign", vec![Arg::Local(RET_FLAG.to_owned()), Arg::Int(0)], stmt_span(stmt))?;
            }
            match stmt {
                Stmt::Let { name, value, span } if self.is_position_expr(value) => {
                    // `let p = player.agent.position` / `let p = (0.5, 0.5)`: the name is the position register the
                    // value was written into, so the kit's position words take it (`pos.move_y(p, -800)`).
                    let Arg::Name(reg) = self.position_value(value, *span)? else {
                        return Err(self.error(*span, "a position is held in a position register"));
                    };
                    self.declare_local(&name.text, &reg, Some(POSITION_KIND.to_owned()));
                }
                Stmt::Let { name, value, span } => {
                    let kind = self.expr_kind(value);
                    let value = self.expr(value)?;
                    let local = format!(":{}", name.text);
                    self.emit("assign", vec![Arg::Local(local.clone()), value], *span)?;
                    self.declare_local(&name.text, &local, kind);
                }
                Stmt::Assign { place, op, value, .. } => self.place_set(place, *op, value)?,
                Stmt::SetIndex { list, index, field, op, value, span } if !field.is_empty() => {
                    // `rows[i].position = v`: read the element and apply the property setter inside the same
                    // bounds guard so an out-of-range index never writes to object ID 0.
                    let element = Expr::Index { list: list.clone(), index: Box::new(index.clone()), span: *span };
                    let Some(kind) = self.expr_kind(&element) else {
                        return Err(self.error(
                            *span,
                            &format!("the elements of '{}' are numbers; give the list a kind to use their properties (`list[N] of ui`)", dotted(list)),
                        ));
                    };
                    let Some((list_info, slot_kind, holder)) = self.list_target(list)? else {
                        return Err(self.error(*span, &format!("'{}' is not a list", dotted(list))));
                    };
                    let (slot, whole) = self.element_slot(list_info, index, *span)?;
                    if let Some(whole) = &whole {
                        self.emit("try_begin", Vec::new(), *span)?;
                        self.emit("is_between", vec![whole.clone(), Arg::Int(0), Arg::Int(list_info.len)], *span)?;
                    }
                    let local = ":_uw_element".to_owned();
                    self.emit(&format!("{slot_kind}_get_slot"), vec![Arg::Local(local.clone()), holder, slot], *span)?;
                    self.locals.push(BTreeMap::new());
                    self.declare_local("_uw_element", &local, Some(kind));
                    let mut parts = vec![Ident { text: "_uw_element".to_owned(), span: *span }];
                    parts.extend(field.iter().cloned());
                    let result = self.place_set(&Path { parts, span: *span }, *op, value);
                    self.locals.pop();
                    result?;
                    if whole.is_some() {
                        self.emit("try_end", Vec::new(), *span)?;
                    }
                }
                Stmt::SetIndex { list, index, op, value, span, .. } => self.index_set(list, index, *op, value, *span)?,
                Stmt::Call(call) => self.call_stmt(call)?,
                Stmt::If { cond, then, otherwise, span } => {
                    self.emit("try_begin", Vec::new(), *span)?;
                    self.cond(cond)?;
                    self.guarded_body(then, otherwise.is_some(), *span)?;
                    if let Some(otherwise) = otherwise {
                        self.emit("else_try", Vec::new(), *span)?;
                        self.block(otherwise)?;
                    }
                    self.emit("try_end", Vec::new(), *span)?;
                }
                Stmt::For { var, iter, filter, body, span } => {
                    let local = format!(":{}", var.text);
                    let kind = self.for_head(&local, iter, *span)?;
                    self.locals.push(BTreeMap::new());
                    self.declare_local(&var.text, &local, kind);
                    let mut result = Ok(());
                    if block_returns(body) {
                        // after a `return` in an earlier turn, the remaining turns do nothing
                        result = self.emit("eq", vec![Arg::Local(RET_FLAG.to_owned()), Arg::Int(0)], *span);
                    }
                    if let (Ok(()), Some(condition)) = (&result, filter) {
                        result = self.cond(condition);
                    }
                    if result.is_ok() {
                        result = self.stmts(body);
                    }
                    self.locals.pop();
                    self.emit("try_end", Vec::new(), *span)?;
                    result?;
                }
                Stmt::After { delay, name, body, span } => self.after_stmt(delay, name.as_ref(), body, *span)?,
                Stmt::Cancel { name, span } => {
                    let global = format!("$uw_{}_after_{}", self.feature, name.text);
                    self.emit("assign", vec![Arg::Global(global), Arg::Int(0)], *span)?;
                    self.cancels.push((self.feature.clone(), name.text.clone(), self.file.clone(), span.line));
                }
                Stmt::Return { value, span } => {
                    if index + 1 != body.len() {
                        return Err(self.error(
                            *span,
                            "`return` must end its block (a Native script cannot stop early)",
                        ));
                    }
                    if let Some(value) = value {
                        let value = self.lang_value(value)?;
                        self.emit("assign", vec![Arg::Reg(0), value], *span)?;
                    }
                    if self.stmts_depth > 1 {
                        self.emit("assign", vec![Arg::Local(RET_FLAG.to_owned()), Arg::Int(1)], *span)?;
                    }
                }
            }
            if early && index + 1 < body.len() {
                // what follows runs only if that statement did not return
                self.emit("try_begin", Vec::new(), stmt_span(stmt))?;
                self.emit("eq", vec![Arg::Local(RET_FLAG.to_owned()), Arg::Int(0)], stmt_span(stmt))?;
                *guards += 1;
            }
        }
        Ok(())
    }

    fn block(&mut self, body: &Block) -> Result<(), Error> {
        self.locals.push(BTreeMap::new());
        let result = self.stmts(body);
        self.locals.pop();
        result
    }

    /// A statement call: a user function, a condition property gating the block, or an action/getter.
    /// `script.give_center_to_faction(…)`: one of the kit's own scripts (the atlas' `scripts` table), when the path
    /// names one and no project function has that name.
    fn kit_script(&self, parts: &[String]) -> Option<String> {
        let [head, name] = parts else { return None };
        if head != "script" || self.local("script").is_some() {
            return None;
        }
        let reference = format!("script_{name}");
        matches!(self.atlas.resolve_ref(&reference), Some((table, _)) if table == "scripts").then_some(reference)
    }

    /// `call_script` of a kit script: every argument as the engine holds it (an id, or a UW number in whole units).
    fn emit_kit_script(&mut self, script: &str, args: &[Expr], span: Span) -> Result<(), Error> {
        let mut call_args = vec![Arg::Name(script.to_owned())];
        for arg in args {
            call_args.push(self.engine_value(arg)?);
        }
        self.emit("call_script", call_args, span)
    }

    fn call_stmt(&mut self, call: &Call) -> Result<(), Error> {
        if let Some(call) = self.player_call(call)? {
            return self.call_stmt(&call);
        }
        let parts: Vec<String> = call.callee.parts.iter().map(|part| part.text.clone()).collect();
        if let Some((script, arity, _)) = self.user_fn(&parts) {
            return self.emit_user_call(&parts, &script, arity, &call.args, call.span);
        }
        if let Some(script) = self.kit_script(&parts) {
            return self.emit_kit_script(&script, &call.args, call.span);
        }
        if self.cond_entry(call)? {
            return Ok(());
        }
        let (prop, args) = self.resolve_call(call)?;
        if !prop.run.is_empty() {
            let subst = Subst { object: Some(&call.callee), value: None, args };
            return self.emit_steps(&prop.run, &subst, call.span);
        }
        if prop.get.is_empty() {
            return Err(self.error(call.span, &format!("'{}' has no operations to run", prop.path)));
        }
        let dest = self.temp();
        let subst = Subst { object: Some(&call.callee), value: Some(dest), args };
        self.emit_steps(&prop.get, &subst, call.span)
    }

    fn user_fn(&self, parts: &[String]) -> Option<(String, usize, bool)> {
        match parts {
            [name] => {
                let &(arity, has_ret) = self.fns.get(&(self.feature.clone(), name.clone()))?;
                Some((format!("script_uw_{}_{}", self.feature, name), arity, has_ret))
            }
            [feature, name] => {
                let &(arity, has_ret) = self.fns.get(&(feature.clone(), name.clone()))?;
                Some((format!("script_uw_{feature}_{name}"), arity, has_ret))
            }
            _ => None,
        }
    }

    fn emit_user_call(
        &mut self,
        parts: &[String],
        script: &str,
        arity: usize,
        args: &[Expr],
        span: Span,
    ) -> Result<(), Error> {
        if args.len() != arity {
            return Err(self.error(
                span,
                &format!("'{}' takes {arity} argument(s)", parts.join(".")),
            ));
        }
        let mut call_args = Vec::with_capacity(1 + args.len());
        call_args.push(Arg::Name(script.to_owned()));
        for arg in args {
            let value = self.expr(arg)?;
            // A text is shown, never stored (§6): as a script parameter it would arrive as the quick string's
            // number and show some other text of the game. Refused until texts can travel (DIL_V1 B2.1).
            if matches!(&value, Arg::Text(_)) || matches!(&value, Arg::Name(name) if is_str_reg(name)) {
                return Err(self.error(
                    arg.span(),
                    &format!(
                        "a text cannot be passed to '{}' yet: it would arrive as a number and show another text; \
                         write the text where it is used (`b = ui.button(\"Pay\")`), or pass a number and pick \
                         the text with if/else inside the function",
                        parts.join(".")
                    ),
                ));
            }
            call_args.push(value);
        }
        self.emit("call_script", call_args, span)
    }

    // ---- places -------------------------------------------------------------------------------

    fn assign_var(&mut self, var: Var, op: AssignOp, value: &Expr, span: Span) -> Result<(), Error> {
        let (target, range) = match var {
            Var::Local(name) => (Arg::Local(name), None),
            Var::Global { name, range } => (Arg::Global(name), range),
        };
        let value = self.lang_value(value)?;
        self.emit_compound(&target, op, value, span)?;
        self.clamp(&target, range, span)
    }

    /// `agent.stamina = v`: read, combine, clamp, write the slot.
    fn assign_field(
        &mut self,
        kind: &str,
        slot: i64,
        range: Option<(i64, i64)>,
        object: Arg,
        op: AssignOp,
        value: &Expr,
        span: Span,
    ) -> Result<(), Error> {
        let get_op = format!("{kind}_get_slot");
        let set_op = format!("{kind}_set_slot");
        let target = self.temp();
        match op {
            AssignOp::Set => {
                let value = self.expr(value)?;
                self.emit("assign", vec![target.clone(), value], span)?;
            }
            _ => {
                self.emit(&get_op, vec![target.clone(), object.clone(), Arg::Int(slot)], span)?;
                let value = self.expr(value)?;
                self.emit_compound(&target, op, value, span)?;
            }
        }
        self.clamp(&target, range, span)?;
        self.emit(&set_op, vec![object, Arg::Int(slot), target], span)
    }

    /// Combines `value` into `target` while preserving UW's fixed-point thousandths scale.
    fn emit_compound(&mut self, target: &Arg, op: AssignOp, value: Arg, span: Span) -> Result<(), Error> {
        if is_text_arg(&value) {
            return Err(self.error(span, "a text is not a number: it can be shown (`\"{…}\"`), not stored or counted"));
        }
        match op {
            AssignOp::Set => self.emit("assign", vec![target.clone(), value], span),
            AssignOp::Add => self.emit("val_add", vec![target.clone(), value], span),
            AssignOp::Sub => self.emit("val_sub", vec![target.clone(), value], span),
            AssignOp::Mul => {
                self.emit("val_mul", vec![target.clone(), value], span)?;
                self.emit("val_div", vec![target.clone(), Arg::Int(1000)], span)
            }
            AssignOp::Div => {
                if matches!(value, Arg::Int(0)) {
                    return Err(self.error(span, "division by zero"));
                }
                self.emit("val_mul", vec![target.clone(), Arg::Int(1000)], span)?;
                self.emit("val_div", vec![target.clone(), value], span)
            }
        }
    }

    /// Emits `val_clamp` when the place declares a range. `in lo..hi` includes `hi`, while the operation's
    /// upper bound is exclusive (header_operations), so the bound goes in as `hi + 1`.
    fn clamp(&mut self, target: &Arg, range: Option<(i64, i64)>, span: Span) -> Result<(), Error> {
        match range {
            Some((lo, hi)) => self.emit(
                "val_clamp",
                vec![target.clone(), Arg::Int(lo), Arg::Int(hi.saturating_add(1))],
                span,
            ),
            None => Ok(()),
        }
    }

    /// The declared variable a path names (a `let`/parameter local, or a UW global).
    fn var_target(&self, parts: &[String]) -> Option<Var> {
        match parts {
            [name] => {
                if let Some(local) = self.local(name) {
                    return Some(Var::Local(local));
                }
                let key = (self.feature.clone(), name.clone());
                self.globals.get(&key).map(|range| Var::Global {
                    name: Self::global_for(&self.feature, name),
                    range: *range,
                })
            }
            [feature, name] => {
                let key = (feature.clone(), name.clone());
                self.globals.get(&key).map(|range| Var::Global {
                    name: Self::global_for(feature, name),
                    range: *range,
                })
            }
            _ => None,
        }
    }

    fn local(&self, name: &str) -> Option<String> {
        self.locals.iter().rev().find_map(|scope| scope.get(name)).map(|local| local.name.clone())
    }

    /// The kind of the object a local holds (`agent` for `for a in agent`), if it holds one.
    fn local_kind(&self, name: &str) -> Option<String> {
        self.locals.iter().rev().find_map(|scope| scope.get(name)).and_then(|local| local.kind.clone())
    }

    fn declare_local(&mut self, name: &str, native: &str, kind: Option<String>) {
        if let Some(scope) = self.locals.last_mut() {
            scope.insert(name.to_owned(), Local { name: native.to_owned(), kind });
        }
    }

    /// A kind of object: the singular of an atlas table operations can name (`troop`, `party`, `item`), or the
    /// subject of the kit's operations (`agent`, `prop_instance`, `player`: `agent_*`, `prop_instance_*`).
    fn is_kind(&self, word: &str) -> bool {
        self.table_of_kind(word).is_some() || self.loop_op_of_kind(word).is_some() || self.is_vocab_subject(word) || {
            let prefix = format!("{word}_");
            self.atlas.ops.iter().any(|op| op.name.starts_with(&prefix))
        }
    }

    /// A word the vocabulary uses as an object: some `word.*` entry works on `{object}` (`ui.text` on an
    /// overlay, `prop.position` on a prop instance). Read from the vocabulary, never a hand list.
    fn is_vocab_subject(&self, word: &str) -> bool {
        let prefix = format!("{word}.");
        self.data.properties.iter().any(|prop| {
            prop.path.starts_with(&prefix)
                && [&prop.get, &prop.set, &prop.run, &prop.cond]
                    .iter()
                    .any(|steps| steps.iter().any(|step| step.args.iter().any(|arg| arg == "{object}")))
        })
    }

    /// The kind of object a kit call gives: a getter of the whole game whose word is a kind
    /// (`ui.button("7")` makes an overlay, so its value is a `ui`). `None` for a number (`math.random_in_range`).
    fn call_kind(&self, call: &Call) -> Option<String> {
        if let Ok(Some(aspect)) = self.player_call(call) {
            return self.call_kind(&aspect);
        }
        let parts: Vec<String> = call.callee.parts.iter().map(|part| part.text.clone()).collect();
        if self.user_fn(&parts).is_some() {
            let key = match parts.as_slice() {
                [name] => (self.feature.clone(), name.clone()),
                [feature, name] => (feature.clone(), name.clone()),
                _ => return None,
            };
            return self.fn_kinds.get(&key).cloned();
        }
        if parts.len() < 2 {
            return None;
        }
        let hit = self.find_property(&parts, Some(call.args.len()))?;
        let prop = &self.data.properties[hit.prop];
        if !prop.kit || prop.get.is_empty() {
            return None;
        }
        let on_object = prop.get.iter().any(|step| step.args.iter().any(|arg| arg == "{object}"));
        if on_object {
            // A getter of a thing named after a kind (`p.stack_get_troop_id(i)` gives a troop).
            let word = parts.last()?;
            let kind = word.strip_suffix("_id").or_else(|| word.strip_suffix("_no"))?;
            let kind = kind.rsplit('_').next().unwrap_or(kind);
            return self.is_kind(kind).then(|| kind.to_owned());
        }
        // A getter of the whole game gives an object only when the kit's operation makes one: the kit names those
        // `create_*` (`create_button_overlay` → a `ui`). Any other (`game.distance_between_positions`) is a number.
        let makes = prop.get.iter().any(|step| step.op.starts_with("create_"));
        if parts.len() != 2 || !makes || !self.is_vocab_subject(&parts[0]) {
            return None;
        }
        Some(parts[0].clone())
    }

    /// The atlas table whose entries are objects of `kind` (`troop` → `troops`).
    fn table_of_kind(&self, kind: &str) -> Option<&'a uw_atlas::Table> {
        let atlas = self.atlas;
        atlas.tables.iter().find(|(name, table)| table.ref_tag.is_some() && singular(name) == kind).map(|(_, table)| table)
    }

    /// The kit's loop over every object of `kind` (`agent` → `try_for_agents`): read from the operation names,
    /// never a hand list.
    fn loop_op_of_kind(&self, kind: &str) -> Option<String> {
        // `try_for_prop_instances` goes over `prop` objects when the vocabulary calls them `prop` (its words are
        // `prop.*`): the loop's word is cut back to the vocabulary's word.
        self.atlas.ops.iter().find_map(|op| {
            let plural = op.name.strip_prefix("try_for_")?;
            if plural.starts_with("range") {
                return None;
            }
            let one = singular(plural);
            let fits = one == kind
                || (one.starts_with(&format!("{kind}_")) && self.is_vocab_subject(kind) && !self.is_vocab_subject(&one));
            fits.then(|| op.name.clone())
        })
    }

    /// The kind of object an expression gives, when the compiler knows it: a kit thing (`party.town_6`) or a
    /// local that holds an object.
    fn expr_kind(&self, e: &Expr) -> Option<String> {
        let path = match e {
            Expr::Path(path) => path,
            Expr::Call(call) => return self.call_kind(call),
            Expr::Index { list, .. } => {
                let key = match list.parts.as_slice() {
                    [name] => (self.feature.clone(), name.text.clone()),
                    [feature, name] => (feature.text.clone(), name.text.clone()),
                    _ => return None,
                };
                return self.list_kinds.get(&key).cloned();
            }
            _ => return None,
        };
        let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
        if let Some(kind) = self.getter_kind(&parts) {
            return Some(kind);
        }
        match parts.as_slice() {
            [name] if self.local(name).is_some() => self.local_kind(name),
            [name] if self.screens.contains_key(&(self.feature.clone(), name.clone())) => Some("presentation".to_owned()),
            [name] if self.menus.contains_key(&(self.feature.clone(), name.clone())) => Some("menu".to_owned()),
            [name] => self.global_kinds.get(&(self.feature.clone(), name.clone())).cloned(),
            [kind, _] if self.record_ref(&parts).is_some() => Some(kind.clone()),
            _ => None,
        }
    }

    /// The kind of object a kit getter gives, read from its word: `agent.troop_id` gives a `troop`, `x.<kind>_no` a
    /// `<kind>` (the kit names an id after its kind). `None` for a number.
    fn getter_kind(&self, parts: &[String]) -> Option<String> {
        if parts.len() < 2 || (parts.len() == 2 && self.record_ref(parts).is_some()) {
            return None;
        }
        let word = parts.last()?;
        let kind = word.strip_suffix("_id").or_else(|| word.strip_suffix("_no"))?;
        if !self.is_kind(kind) {
            return None;
        }
        let hit = self.find_property(parts, None)?;
        let prop = &self.data.properties[hit.prop];
        (prop.kit && !prop.get.is_empty() && !prop.vector).then(|| kind.to_owned())
    }

    /// Up to three kit words close to the one written, each with what it does (the kit's Turkish note from
    /// `kit-meta/aciklama`), for an "unknown" message: the same word on this kind, or a word spelled nearly alike.
    fn suggest(&self, parts: &[String]) -> String {
        let Some(word) = parts.last() else { return String::new() };
        let kinds = self.kind_words(&parts[..parts.len() - 1]);
        let kind = kinds.last().cloned().unwrap_or_default();
        let mut scored: Vec<(usize, &Property)> = Vec::new();
        for prop in &self.data.properties {
            let head = prop.path.split('(').next().unwrap_or(&prop.path);
            let Some((subject, name)) = head.rsplit_once('.') else { continue };
            let distance = edit_distance(word, name);
            let close = distance <= (word.len() / 3).max(1) || (word.len() >= 4 && name.contains(word.as_str()));
            if !close {
                continue;
            }
            let same_kind = subject.rsplit('.').next() == Some(kind.as_str());
            scored.push((distance + if same_kind { 0 } else { 3 }, prop));
        }
        scored.sort_by_key(|(score, prop)| (*score, prop.path.clone()));
        scored.dedup_by(|a, b| a.1.path == b.1.path);
        let lines: Vec<String> = scored
            .iter()
            .take(3)
            .map(|(_, prop)| {
                let native = prop.get.iter().chain(&prop.set).chain(&prop.run).chain(&prop.cond).next().map(|step| step.op.as_str());
                match native.and_then(kit::op_note) {
                    Some(note) => format!("\n  did you mean `{}`? ({note})", prop.path),
                    None => format!("\n  did you mean `{}`?", prop.path),
                }
            })
            .collect();
        lines.concat()
    }

    /// The object path as kind words for matching the vocabulary: a local holding an object stands for its kind
    /// (`a` of `for a in agent` → `agent`), so `a.hit_points` finds `agent.hit_points`.
    fn kind_words(&self, object: &[String]) -> Vec<String> {
        if let [name] = object {
            if let Some(local) = self.locals.iter().rev().find_map(|scope| scope.get(name)) {
                return match &local.kind {
                    Some(kind) => vec![kind.clone()],
                    None => object.to_vec(),
                };
            }
            if let Some(kind) = self.global_kinds.get(&(self.feature.clone(), name.clone())) {
                return vec![kind.clone()];
            }
            if self.screens.contains_key(&(self.feature.clone(), name.clone())) {
                return vec!["presentation".to_owned()];
            }
            if self.menus.contains_key(&(self.feature.clone(), name.clone())) {
                return vec!["menu".to_owned()];
            }
        }
        // A kit thing (`troop.player`) is an object of its kind: `troop.player.mark` is the troop field `mark`.
        if object.len() == 2 && self.record_ref(object).is_some() {
            return vec![object[0].clone()];
        }
        // A getter that gives an object (`a.troop_id`): `a.troop_id.name` is the troop's name.
        if let Some(kind) = self.getter_kind(object) {
            return vec![kind];
        }
        object.to_vec()
    }

    /// Opens the loop of a `for` and returns the kind of object its variable holds (`None` for a number).
    /// - `lo..hi` (or `(lo, hi)`): whole numbers from lo up to hi, hi excluded; the variable is a UW number.
    /// - a kind of engine object (`agent`, `party`, `player`, `prop_instance`): the kit's `try_for_<kind>s`,
    ///   with that operation's optional parameters written as call arguments (`prop_instance(scene_prop.x)`).
    /// - a kind of kit thing (`troop`, `item`, `faction`, …): every entry of its table, by id.
    fn for_head(&mut self, local: &str, iter: &Expr, span: Span) -> Result<Option<String>, Error> {
        if let Expr::Tuple { items, .. } = iter {
            if items.len() == 2 {
                let lo = self.expr(&items[0])?;
                let lo = self.to_engine(lo, span)?;
                let hi = self.expr(&items[1])?;
                let hi = self.to_engine(hi, span)?;
                // (try_for_range,<destination>,<lower bound>,<upper bound>), upper exclusive. The engine counts in
                // whole numbers; the variable is a UW number (thousandths) like every other.
                let counter = format!("{local}_n");
                self.emit("try_for_range", vec![Arg::Local(counter.clone()), lo, hi], span)?;
                self.emit("store_mul", vec![Arg::Local(local.to_owned()), Arg::Local(counter), Arg::Int(1000)], span)?;
                return Ok(None);
            }
        }
        // `for x in cells`: every element of a list, in order.
        if let Expr::Path(path) = iter {
            if let Some((list, kind, holder)) = self.list_target(path)? {
                let counter = format!("{local}_n");
                self.emit("try_for_range", vec![Arg::Local(counter.clone()), Arg::Int(0), Arg::Int(list.len)], span)?;
                let slot = self.temp();
                self.emit("store_add", vec![slot.clone(), Arg::Local(counter), Arg::Int(list.base)], span)?;
                self.emit(&format!("{kind}_get_slot"), vec![Arg::Local(local.to_owned()), holder, slot], span)?;
                let probe = Expr::Index { list: path.clone(), index: Box::new(Expr::Number { milli: 0, span }), span };
                return Ok(self.expr_kind(&probe));
            }
        }
        let (kind, args) = match iter {
            Expr::Path(path) if path.parts.len() == 1 => (&path.parts[0], &[][..]),
            Expr::Call(call) if call.callee.parts.len() == 1 => (&call.callee.parts[0], call.args.as_slice()),
            other => return Err(self.error(other.span(), FOR_HELP)),
        };
        if self.local(&kind.text).is_some() || self.var_target(std::slice::from_ref(&kind.text)).is_some() {
            return Err(self.error(kind.span, FOR_HELP));
        }
        if let Some(op) = self.loop_op_of_kind(&kind.text) {
            let mut op_args = vec![Arg::Local(local.to_owned())];
            for arg in args {
                let value = match arg {
                    Expr::Path(path) => self.value_path_in(path, true)?,
                    other => self.engine_value(other)?,
                };
                op_args.push(value);
            }
            self.emit(&op, op_args, span)?;
            return Ok(Some(kind.text.clone()));
        }
        if let Some(table) = self.table_of_kind(&kind.text) {
            if !args.is_empty() {
                return Err(self.error(span, &format!("`for … in {}` takes no arguments", kind.text)));
            }
            let count = table.entries.len() as i64;
            self.emit("try_for_range", vec![Arg::Local(local.to_owned()), Arg::Int(0), Arg::Int(count)], span)?;
            return Ok(Some(kind.text.clone()));
        }
        Err(self.error(kind.span, &format!("'{}' is not a kind of object. {FOR_HELP}", kind.text)))
    }

    /// The field a path names: `(kind, slot, range)`. The last part is the field name and its kind must end
    /// the object, so `player.agent.stamina` is the stamina of the player's agent.
    fn field_target(&self, parts: &[String]) -> Option<(String, i64, Option<(i64, i64)>)> {
        let last = parts.last()?;
        let object = &self.kind_words(&parts[..parts.len() - 1]);
        let mut found = None;
        for ((kind, name), field) in &self.fields {
            if name != last || !object.last().is_some_and(|tail| tail == kind) {
                continue;
            }
            if found.is_some() {
                return None; // two kinds declare this name
            }
            found = Some((kind.clone(), field.slot, field.range));
        }
        found
    }

    /// The object in front of a place: the path without its last part (`player.agent` of `player.agent.speed`).
    fn object_of(&mut self, path: &Path) -> Result<Arg, Error> {
        if path.parts.len() < 2 {
            return Err(self.error(
                path.span,
                &format!("'{}' needs an object in front of it", dotted(path)),
            ));
        }
        let mut parts = path.parts.clone();
        parts.pop();
        self.value_path_in(&Path { parts, span: path.span }, true)
    }

    // ---- values -------------------------------------------------------------------------------

    fn value_path(&mut self, path: &Path) -> Result<Arg, Error> {
        self.value_path_in(path, false)
    }

    /// The engine's number for a language value (thousandths → whole units).
    fn to_engine(&mut self, value: Arg, span: Span) -> Result<Arg, Error> {
        match value {
            Arg::Int(milli) => Ok(Arg::Int(milli / 1000)),
            other => {
                let temp = self.temp();
                self.emit("store_div", vec![temp.clone(), other, Arg::Int(1000)], span)?;
                Ok(temp)
            }
        }
    }

    /// A position register for a vector value (`agent.speed`). The registers are the compiler's own
    /// (CORE-v0 §4: registers never show); they rotate over `pos56..pos62` (`pos63` is reserved by
    /// Native across script calls), skipping every register held by a live `let` position local or
    /// pinned by the current expression.
    fn pos_reg(&mut self, span: Span) -> Result<Arg, Error> {
        let mut reserved: std::collections::BTreeSet<&str> = self
            .locals
            .iter()
            .flat_map(|scope| scope.values())
            .filter(|local| local.kind.as_deref() == Some(POSITION_KIND))
            .map(|local| local.name.as_str())
            .collect();
        for pin in &self.pos_pins {
            reserved.insert(pin.as_str());
        }
        for offset in 0..POS_REGS {
            let idx = (self.next_pos + offset) % POS_REGS;
            let reg = format!("pos{}", POS_REG_FIRST + idx);
            if !reserved.contains(reg.as_str()) {
                self.next_pos = idx + 1;
                return Ok(Arg::Name(reg));
            }
        }
        Err(self.error(
            span,
            &format!(
                "all {POS_REGS} position registers are held by live `let` position variables; \
                 keep fewer live position locals in the same scope"
            ),
        ))
    }

    /// A position written `(x, y)` or `(x, y, z)` (UW numbers): one of the compiler's position registers, filled
    /// with the kit's position operations at fixed point 1000, so `(0.5, 0.25)` is half across and a quarter up
    /// on screen, or metres in a scene.
    fn position_value(&mut self, e: &Expr, span: Span) -> Result<Arg, Error> {
        if let Some(reg) = self.position_local(e) {
            return Ok(Arg::Name(reg));
        }
        // A position value of the kit (`a.position`, `player.agent.look_position`) goes in as it is.
        if let Expr::Path(path) = e {
            let path = self.player_aspect(path, None, false)?.unwrap_or_else(|| path.clone());
            let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
            if let Some(index) = self.vector_property(&parts) {
                let prop = self.data.properties[index].clone();
                return self.vector_get(&path, &prop);
            }
        }
        let Expr::Tuple { items, .. } = e else {
            return Err(self.error(e.span(), "a position is written `(x, y)` or `(x, y, z)`"));
        };
        if !(2..=3).contains(&items.len()) {
            return Err(self.error(e.span(), "a position is written `(x, y)` or `(x, y, z)`"));
        }
        let mut values = Vec::with_capacity(items.len());
        for item in items {
            values.push(self.expr(item)?);
        }
        let pos = self.pos_reg(span)?;
        self.emit("init_position", vec![pos.clone()], span)?;
        self.emit("set_fixed_point_multiplier", vec![Arg::Int(1000)], span)?;
        for (axis, value) in ["x", "y", "z"].iter().zip(values) {
            self.emit(&format!("position_set_{axis}"), vec![pos.clone(), value], span)?;
        }
        Ok(pos)
    }

    /// The register of a position local (`let p = player.agent.position`), when `e` names one.
    fn position_local(&self, e: &Expr) -> Option<String> {
        let Expr::Path(path) = e else { return None };
        let [part] = path.parts.as_slice() else { return None };
        (self.local_kind(&part.text).as_deref() == Some(POSITION_KIND)).then(|| self.local(&part.text)).flatten()
    }

    /// True when `e` is a position: `(x, y)` / `(x, y, z)`, a kit position value or a position local.
    fn is_position_expr(&self, e: &Expr) -> bool {
        match e {
            Expr::Tuple { items, .. } => (2..=3).contains(&items.len()),
            Expr::Path(path) => {
                let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
                self.position_local(e).is_some() || self.vector_property(&parts).is_some() || {
                    // `player.agent.position`: the player's aspect resolves to the agent's word
                    let aspect = (parts.first().map(String::as_str) == Some("player"))
                        .then(|| parts.iter().skip(1).cloned().collect::<Vec<_>>());
                    aspect.is_some_and(|rest| {
                        let mut agent = vec!["agent".to_owned()];
                        agent.extend(rest.into_iter().skip_while(|p| p == "agent"));
                        self.vector_property(&agent).is_some()
                    })
                }
            }
            _ => false,
        }
    }

    /// A string register for a text value. The registers are the compiler's own (CORE-v0 §4); they rotate
    /// over `s60..s67`.
    fn str_reg(&mut self) -> Arg {
        let reg = Arg::Name(format!("s{}", 60 + self.next_str % 8));
        self.next_str += 1;
        reg
    }

    /// Where a getter writes: a text goes into a string register, anything else into a fresh local.
    fn dest_for(&mut self, prop: &Property) -> Arg {
        if prop.unit.as_deref() == Some("text") {
            self.str_reg()
        } else {
            self.temp()
        }
    }

    /// Reads a vector property (`player.agent.speed`) into a fresh position register.
    fn vector_get(&mut self, path: &Path, prop: &Property) -> Result<Arg, Error> {
        let pos = self.pos_reg(path.span)?;
        let subst = Subst { object: Some(path), value: Some(pos.clone()), args: Vec::new() };
        self.emit_steps(&prop.get, &subst, path.span)?;
        Ok(pos)
    }

    /// `path` names a vector property: its index.
    fn vector_property(&self, parts: &[String]) -> Option<usize> {
        let hit = self.find_property(parts, None)?;
        self.data.properties[hit.prop].vector.then_some(hit.prop)
    }

    /// A value path. `raw` asks for the engine's own number (an object id for `{object}`): language numbers
    /// are thousandths, so a variable is divided and a kit getter is left unscaled.
    fn value_path_in(&mut self, path: &Path, raw: bool) -> Result<Arg, Error> {
        let value = self.value_path_lang(path, raw)?;
        match value {
            Scaled::Lang(arg) if raw => self.to_engine(arg, path.span),
            Scaled::Lang(arg) | Scaled::Engine(arg) => Ok(arg),
        }
    }

    fn value_path_lang(&mut self, path: &Path, raw: bool) -> Result<Scaled, Error> {
        if let Some(aspect) = self.player_aspect(path, None, false)? {
            return self.value_path_lang(&aspect, raw);
        }
        let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
        let span = path.span;
        if let [name] = parts.as_slice() {
            if let (Some(local), Some(POSITION_KIND)) = (self.local(name), self.local_kind(name).as_deref()) {
                return Ok(Scaled::Engine(Arg::Name(local)));
            }
            if let (Some(local), Some(_)) = (self.local(name), self.local_kind(name)) {
                // An object (`a` of `for a in agent`): the engine's id, as it is.
                return Ok(Scaled::Engine(Arg::Local(local)));
            }
            if self.local(name).is_none() {
                let key = (self.feature.clone(), name.clone());
                if self.global_kinds.contains_key(&key) {
                    return Ok(Scaled::Engine(Arg::Global(Self::global_for(&self.feature, name))));
                }
                if let Some(id) = self.screens.get(&key).or_else(|| self.menus.get(&key)) {
                    return Ok(Scaled::Engine(Arg::Name(id.clone())));
                }
            }
        }
        if let Some(troop) = self.text_target(&parts) {
            let reg = self.str_reg();
            self.troop_name_steps(&troop, reg.clone(), false, span)?;
            return Ok(Scaled::Engine(reg));
        }
        if let Some(global) = self.kit_global(&parts, span)? {
            return Ok(Scaled::Engine(global));
        }
        if let Some(var) = self.var_target(&parts) {
            return Ok(Scaled::Lang(match var {
                Var::Local(name) => Arg::Local(name),
                Var::Global { name, .. } => Arg::Global(name),
            }));
        }
        if let [name] = parts.as_slice() {
            let key = (self.feature.clone(), name.clone());
            if let Some(constant) = self.consts.get(&key).cloned() {
                if self.resolving.contains(&key) {
                    return Err(self.error(span, &format!("constant '{name}' uses itself")));
                }
                self.resolving.push(key);
                let value = self.expr(&constant);
                self.resolving.pop();
                return value.map(Scaled::Lang);
            }
        }
        // `cells.length`: the number of elements (a list's size is fixed).
        if parts.len() >= 2 && parts.last().is_some_and(|last| last == "length") {
            let list_path = Path { parts: path.parts[..parts.len() - 1].to_vec(), span };
            if let Some((list, _, _)) = self.list_target(&list_path)? {
                return Ok(Scaled::Lang(Arg::Int(list.len * 1000)));
            }
        }
        if let Some((kind, slot, _range)) = self.field_target(&parts) {
            let object = self.object_of(path)?;
            let dest = self.temp();
            self.emit(
                &format!("{kind}_get_slot"),
                vec![dest.clone(), object, Arg::Int(slot)],
                span,
            )?;
            return Ok(Scaled::Lang(dest));
        }
        // A kit thing by name (`troop.player`): the engine's reference, as it is (an id, not a number).
        if let Some(reference) = self.record_ref(&parts) {
            return Ok(Scaled::Engine(Arg::Name(reference)));
        }
        // `speed.x`: one component of a vector value, in metres (thousandths, like every number).
        if let Some((axis, prefix)) = parts.split_last() {
            if matches!(axis.as_str(), "x" | "y" | "z") && prefix.len() == 1 {
                // `p.x` of a position local (`let p = player.agent.position`)
                let named = Expr::Path(Path { parts: path.parts[..1].to_vec(), span });
                if let Some(reg) = self.position_local(&named) {
                    self.emit("set_fixed_point_multiplier", vec![Arg::Int(1000)], span)?;
                    let dest = self.temp();
                    self.emit(&format!("position_get_{axis}"), vec![dest.clone(), Arg::Name(reg)], span)?;
                    return Ok(Scaled::Lang(dest));
                }
            }
            if matches!(axis.as_str(), "x" | "y" | "z") && prefix.len() >= 2 {
                if let Some(index) = self.vector_property(prefix) {
                    let prop = self.data.properties[index].clone();
                    let vector_path = Path { parts: path.parts[..prefix.len()].to_vec(), span };
                    let pos = self.vector_get(&vector_path, &prop)?;
                    self.emit("set_fixed_point_multiplier", vec![Arg::Int(1000)], span)?;
                    let dest = self.temp();
                    self.emit(&format!("position_get_{axis}"), vec![dest.clone(), pos], span)?;
                    return Ok(Scaled::Lang(dest));
                }
            }
        }
        if let Some(hit) = self.find_property(&parts, None) {
            let prop = self.data.properties[hit.prop].clone();
            if prop.get.is_empty() && !prop.cond.is_empty() {
                // A yes/no property read as a value: the number 1 when its condition holds, 0 otherwise.
                let dest = self.temp();
                self.emit("assign", vec![dest.clone(), Arg::Int(0)], span)?;
                self.emit("try_begin", Vec::new(), span)?;
                let subst = Subst { object: Some(path), value: None, args: Vec::new() };
                self.emit_steps(&prop.cond, &subst, span)?;
                self.emit("assign", vec![dest.clone(), Arg::Int(1000)], span)?;
                self.emit("try_end", Vec::new(), span)?;
                return Ok(Scaled::Lang(dest));
            }
            if prop.get.is_empty() {
                return Err(self.error(span, &format!("'{}' has no value", prop.path)));
            }
            if prop.vector {
                // A vector used as a number is its length (metres): the distance from the origin.
                let pos = self.vector_get(path, &prop)?;
                let prev_pins = self.pos_pins.len();
                if let Arg::Name(reg) = &pos {
                    self.pos_pins.push(reg.clone());
                }
                let origin = self.pos_reg(span);
                self.pos_pins.truncate(prev_pins);
                let origin = origin?;
                self.emit("init_position", vec![origin.clone()], span)?;
                let dest = self.temp();
                self.emit("get_distance_between_positions", vec![dest.clone(), pos, origin], span)?;
                self.emit("val_mul", vec![dest.clone(), Arg::Int(10)], span)?; // centimetres → thousandths of a metre
                return Ok(Scaled::Lang(dest));
            }
            let dest = self.dest_for(&prop);
            let subst = Subst { object: Some(path), value: Some(dest.clone()), args: Vec::new() };
            self.emit_steps(&prop.get, &subst, span)?;
            if prop.unit.as_deref() == Some("int") && !raw && self.getter_kind(&parts).is_none() {
                // The engine's whole units → the language's thousandths (an object's id stays as it is).
                self.emit("val_mul", vec![dest.clone(), Arg::Int(1000)], span)?;
                return Ok(Scaled::Lang(dest));
            }
            return Ok(Scaled::Engine(dest));
        }
        // A kit constant by its easy name (`ca.strength`): the engine's value, as it is. The atlas must know it.
        if let Some(native) = kit::kit_constant(&parts.join(".")) {
            if self.atlas.constant(native).is_some() {
                return Ok(Scaled::Engine(Arg::Name(native.to_owned())));
            }
        }
        // `t.occupation`: a slot of the kit's own (`slot_troop_occupation`), the engine's value as it is.
        if let Some((kind, native)) = self.kit_slot_target(&parts) {
            let object = self.object_of(path)?;
            let dest = self.temp();
            self.emit(&format!("{kind}_get_slot"), vec![dest.clone(), object, Arg::Name(native)], span)?;
            return Ok(Scaled::Engine(dest));
        }
        Err(self.error(span, &format!("unknown name '{}'{}", parts.join("."), self.suggest(&parts))))
    }

    fn call_value(&mut self, call: &Call) -> Result<Arg, Error> {
        if let Some(call) = self.player_call(call)? {
            return self.call_value(&call);
        }
        let parts: Vec<String> = call.callee.parts.iter().map(|part| part.text.clone()).collect();
        if let Some((script, arity, has_ret)) = self.user_fn(&parts) {
            if !has_ret {
                return Err(self.error(
                    call.span,
                    &format!("'{}' returns no value: call it as a statement of its own", parts.join(".")),
                ));
            }
            self.emit_user_call(&parts, &script, arity, &call.args, call.span)?;
            let dest = self.temp();
            self.emit("assign", vec![dest.clone(), Arg::Reg(0)], call.span)?;
            return Ok(dest);
        }
        if let Some(script) = self.kit_script(&parts) {
            // a kit script's answer is in reg0, as the engine holds it
            self.emit_kit_script(&script, &call.args, call.span)?;
            let dest = self.temp();
            self.emit("assign", vec![dest.clone(), Arg::Reg(0)], call.span)?;
            return Ok(dest);
        }
        let makes_object = self.call_kind(call).is_some();
        let (prop, args) = self.resolve_call(call)?;
        let object = Some(&call.callee);
        if !prop.get.is_empty() {
            let dest = self.dest_for(&prop);
            let subst = Subst { object, value: Some(dest.clone()), args };
            self.emit_steps(&prop.get, &subst, call.span)?;
            if prop.unit.as_deref() == Some("int") && !makes_object {
                self.emit("val_mul", vec![dest.clone(), Arg::Int(1000)], call.span)?;
            }
            return Ok(dest);
        }
        if !prop.cond.is_empty() {
            let dest = self.temp();
            self.emit("assign", vec![dest.clone(), Arg::Int(0)], call.span)?;
            self.emit("try_begin", Vec::new(), call.span)?;
            let subst = Subst { object, value: None, args };
            self.emit_steps(&prop.cond, &subst, call.span)?;
            self.emit("assign", vec![dest.clone(), Arg::Int(1)], call.span)?;
            self.emit("try_end", Vec::new(), call.span)?;
            return Ok(dest);
        }
        if !prop.run.is_empty() {
            return Err(self.error(
                call.span,
                &format!("'{}' is an action: write it as a statement of its own, it has no value", prop.path),
            ));
        }
        Err(self.error(call.span, &format!("'{}' has no value", prop.path)))
    }

    /// `"Gold: {gold}"` → a quick string the engine fills in when it shows it. A number goes into one of
    /// the compiler's own registers (`reg52..reg59`, never used by Native) as whole units; a text value is
    /// inlined (a literal) or referenced by its string register (`{s60}`). Registers never show (CORE-v0 §4).
    fn text_value(&mut self, parts: &[TextPart], span: Span) -> Result<Arg, Error> {
        let mut text = String::from("@");
        let mut regs = 0usize;
        for part in parts {
            match part {
                TextPart::Literal(literal) => text.push_str(literal),
                TextPart::Expr(expr) if self.is_kit_global(expr) => {
                    // a kit global or slot already holds whole units: shown as it is
                    if regs == TEXT_REGS {
                        return Err(self.error(span, &format!("a text can show at most {TEXT_REGS} numbers; split it into two texts")));
                    }
                    let reg = TEXT_REG_FIRST + (self.next_text_reg % TEXT_REGS) as u8;
                    self.next_text_reg += 1;
                    regs += 1;
                    let raw = self.expr(expr)?;
                    self.emit("assign", vec![Arg::Reg(reg), raw], span)?;
                    text.push_str(&format!("{{reg{reg}}}"));
                }
                TextPart::Expr(expr) => match self.expr(expr)? {
                    Arg::Text(inner) => text.push_str(inner.strip_prefix('@').unwrap_or(&inner)),
                    Arg::Name(name) if is_str_reg(&name) => {
                        text.push('{');
                        text.push_str(&name);
                        text.push('}');
                    }
                    number => {
                        if regs == TEXT_REGS {
                            return Err(self.error(
                                span,
                                &format!("a text can show at most {TEXT_REGS} numbers; split it into two texts"),
                            ));
                        }
                        // Rotating over the whole build keeps two texts of one operation apart.
                        let reg = TEXT_REG_FIRST + (self.next_text_reg % TEXT_REGS) as u8;
                        self.next_text_reg += 1;
                        regs += 1;
                        let whole = self.to_engine(number, span)?;
                        self.emit("assign", vec![Arg::Reg(reg), whole], span)?;
                        text.push_str(&format!("{{reg{reg}}}"));
                    }
                },
            }
        }
        Ok(Arg::Text(text))
    }

    fn arith_expr(&mut self, op: BinOp, left: &Expr, right: &Expr, span: Span) -> Result<Arg, Error> {
        let left = self.lang_value(left)?;
        let right = self.lang_value(right)?;
        let name = match op {
            BinOp::Add => "store_add",
            BinOp::Sub => "store_sub",
            BinOp::Mul => "store_mul",
            BinOp::Div => "store_div",
            BinOp::Or | BinOp::And | BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt
            | BinOp::Ge => return Err(self.error(span, "this operator has no value")),
        };
        self.arith(left, name, right, span)
    }

    /// Folds two numbers; otherwise writes the operation into a fresh local, keeping thousandths scale.
    fn arith(&mut self, left: Arg, name: &str, right: Arg, span: Span) -> Result<Arg, Error> {
        if is_text_arg(&left) || is_text_arg(&right) {
            return Err(self.error(span, "a text is not a number: it cannot be added, taken away, multiplied or divided"));
        }
        if name == "store_div" && matches!(right, Arg::Int(0)) {
            return Err(self.error(span, "division by zero"));
        }
        if let (Arg::Int(left), Arg::Int(right)) = (&left, &right) {
            let folded = match name {
                "store_add" => Some(left.wrapping_add(*right)),
                "store_sub" => Some(left.wrapping_sub(*right)),
                "store_mul" => Some(((*left as i128 * *right as i128) / 1000) as i64),
                "store_div" => Some(((*left as i128 * 1000) / (*right as i128)) as i64),
                _ => None,
            };
            if let Some(folded) = folded {
                return Ok(Arg::Int(folded));
            }
        }
        let dest = self.temp();
        match name {
            "store_mul" => {
                self.emit("store_mul", vec![dest.clone(), left, right], span)?;
                self.emit("val_div", vec![dest.clone(), Arg::Int(1000)], span)?;
            }
            "store_div" => {
                self.emit("store_mul", vec![dest.clone(), left, Arg::Int(1000)], span)?;
                self.emit("val_div", vec![dest.clone(), right], span)?;
            }
            _ => {
                self.emit(name, vec![dest.clone(), left, right], span)?;
            }
        }
        Ok(dest)
    }

    /// A condition as a value: 1 when it holds, 0 when it does not.
    fn cond_value(&mut self, e: &Expr) -> Result<Arg, Error> {
        let span = e.span();
        let flag = self.temp();
        self.emit("assign", vec![flag.clone(), Arg::Int(0)], span)?;
        self.emit("try_begin", Vec::new(), span)?;
        self.cond(e)?;
        // true is the number 1, which UW holds as 1000 like every number (`is_lord(t) == 1` must hold)
        self.emit("assign", vec![flag.clone(), Arg::Int(1000)], span)?;
        self.emit("try_end", Vec::new(), span)?;
        Ok(flag)
    }

    // ---- conditions ---------------------------------------------------------------------------

    /// Writes the conditions of an expression into the current block: they hold, or the block fails.
    fn cond(&mut self, e: &Expr) -> Result<(), Error> {
        match e {
            Expr::Binary { op, left, right, span } => match op {
                BinOp::And => {
                    self.cond(left)?;
                    self.cond(right)
                }
                BinOp::Or => self.cond_or(left, right, *span),
                BinOp::Eq => self.compare("eq", left, right, *span),
                BinOp::Ne => self.compare("neq", left, right, *span),
                BinOp::Lt => self.compare("lt", left, right, *span),
                BinOp::Le => self.compare("le", left, right, *span),
                BinOp::Gt => self.compare("gt", left, right, *span),
                BinOp::Ge => self.compare("ge", left, right, *span),
                BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div => self.cond_of_value(e),
            },
            Expr::Unary { not: true, expr, span, .. } => self.cond_not(expr, *span),
            Expr::Call(call) => {
                if self.cond_entry(call)? {
                    return Ok(());
                }
                self.cond_of_value(e)
            }
            Expr::Path(path) => {
                if let Some(aspect) = self.player_aspect(path, None, false)? {
                    return self.cond(&Expr::Path(aspect));
                }
                if self.cond_path(path)? {
                    return Ok(());
                }
                self.cond_of_value(e)
            }
            other => self.cond_of_value(other),
        }
    }

    /// A property with a condition and no value used as a condition (`player.agent.moving`): emits the
    /// condition directly. `false` when the path is a variable, a field, a constant or another property.
    fn cond_path(&mut self, path: &Path) -> Result<bool, Error> {
        let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
        if self.var_target(&parts).is_some() || self.field_target(&parts).is_some() {
            return Ok(false);
        }
        if parts.len() == 1 && self.consts.contains_key(&(self.feature.clone(), parts[0].clone())) {
            return Ok(false);
        }
        let Some(hit) = self.find_property(&parts, None) else { return Ok(false) };
        let prop = self.data.properties[hit.prop].clone();
        if prop.cond.is_empty() || !prop.get.is_empty() {
            return Ok(false);
        }
        let subst = Subst { object: Some(path), value: None, args: Vec::new() };
        self.emit_steps(&prop.cond, &subst, path.span)?;
        Ok(true)
    }

    /// A value used as a condition: it holds when it is not zero.
    fn cond_of_value(&mut self, e: &Expr) -> Result<(), Error> {
        let span = e.span();
        let value = self.expr(e)?;
        self.emit("neq", vec![value, Arg::Int(0)], span)
    }

    fn compare(&mut self, name: &str, left: &Expr, right: &Expr, span: Span) -> Result<(), Error> {
        // An object (a kit thing such as `scene.town_6_center`, a typed object value) holds a raw engine ID:
        // compare both sides in engine units so ids are never scaled by 1000.
        if self.expr_kind(left).is_some() || self.expr_kind(right).is_some() {
            let left = self.engine_value(left)?;
            let right = self.engine_value(right)?;
            return self.emit(name, vec![left, right], span);
        }
        // A kit global or kit slot holds whole engine units (or a raw constant/id). Keep raw comparisons
        // against other engine values or exact whole-integer constants, and scale to thousandths against
        // fractional or runtime UW numbers so fractional precision is never truncated (`1 == 1.5` is false).
        if self.is_kit_global(left) || self.is_kit_global(right) {
            let left_s = self.scaled_value(left)?;
            let right_s = self.scaled_value(right)?;
            let (Scaled::Engine(la) | Scaled::Lang(la)) = &left_s;
            let (Scaled::Engine(ra) | Scaled::Lang(ra)) = &right_s;
            if is_text_arg(la) || is_text_arg(ra) {
                return Err(self.error(span, "cannot compare a text with a kit global or slot"));
            }
            let (l, r) = match (left_s, right_s) {
                (Scaled::Engine(l), Scaled::Engine(r)) => (l, r),
                (Scaled::Engine(l), Scaled::Lang(Arg::Int(m))) if m % 1000 == 0 => (l, Arg::Int(m / 1000)),
                (Scaled::Lang(Arg::Int(m)), Scaled::Engine(r)) if m % 1000 == 0 => (Arg::Int(m / 1000), r),
                (Scaled::Engine(l), Scaled::Lang(r)) => {
                    let scaled = self.temp();
                    self.emit("store_mul", vec![scaled.clone(), l, Arg::Int(1000)], span)?;
                    (scaled, r)
                }
                (Scaled::Lang(l), Scaled::Engine(r)) => {
                    let scaled = self.temp();
                    self.emit("store_mul", vec![scaled.clone(), r, Arg::Int(1000)], span)?;
                    (l, scaled)
                }
                (Scaled::Lang(l), Scaled::Lang(r)) => (l, r),
            };
            return self.emit(name, vec![l, r], span);
        }
        let left = self.expr(left)?;
        let right = self.expr(right)?;
        if is_text_arg(&left) || is_text_arg(&right) {
            // Warband 1.171 has one text test, `str_is_empty`: a text compares only with "".
            let empty = |arg: &Arg| matches!(arg, Arg::Text(t) if t == "@" || t.is_empty());
            let other = match (empty(&left), empty(&right)) {
                (_, true) => left,
                (true, false) => right,
                _ => {
                    return Err(self.error(
                        span,
                        "Warband cannot compare two texts (the kit has only `str_is_empty`); compare with \"\" or keep a number beside the text",
                    ))
                }
            };
            let neg = match name {
                "eq" => false,
                "neq" => true,
                _ => return Err(self.error(span, "a text only takes `==` and `!=` (with \"\")")),
            };
            let reg = self.text_reg(other, span)?;
            self.push(Op { name: "str_is_empty".into(), args: vec![reg], neg, this_or_next: false });
            return Ok(());
        }
        self.emit(name, vec![left, right], span)
    }

    /// `a or b`. One condition on the left joins the group of `b` (`this_or_next|`); a left side with
    /// several conditions needs the try-block form.
    fn cond_or(&mut self, left: &Expr, right: &Expr, span: Span) -> Result<(), Error> {
        self.begin_block();
        let result = self.cond(left);
        let mut left_ops = self.end_block();
        result?;
        self.begin_block();
        let result = self.cond(right);
        let right_ops = self.end_block();
        result?;
        // `this_or_next|A` ORs A with the very next operation only: `this_or_next|A, B, C` is (A or B) and C. So the
        // two sides join only when the right side is a pure OR chain (conditions only, each but the last marked
        // `this_or_next`): anything else after A (a second condition of an `and`, a `store_*` that always holds)
        // would change the meaning. The left side may compute temporaries before its one condition.
        let right_pure = !right_ops.is_empty()
            && right_ops.iter().all(|op| self.can_fail(op))
            && right_ops[..right_ops.len() - 1].iter().all(|op| op.this_or_next);
        // the left side: temporaries then one condition, or itself a pure OR chain (`a or b` of `a or b or c`)
        let left_single = left_ops.last().is_some_and(|last| self.can_fail(last))
            && (left_ops[..left_ops.len() - 1].iter().all(|op| !self.can_fail(op))
                || left_ops[..left_ops.len() - 1].iter().all(|op| self.can_fail(op) && op.this_or_next));
        if right_pure && left_single {
            if let Some(last) = left_ops.last_mut() {
                last.this_or_next = true;
            }
            for op in left_ops.into_iter().chain(right_ops) {
                self.push(op);
            }
            return Ok(());
        }
        let flag = self.temp();
        self.emit("assign", vec![flag.clone(), Arg::Int(0)], span)?;
        self.emit("try_begin", Vec::new(), span)?;
        for op in left_ops {
            self.push(op);
        }
        self.emit("assign", vec![flag.clone(), Arg::Int(1)], span)?;
        self.emit("else_try", Vec::new(), span)?;
        for op in right_ops {
            self.push(op);
        }
        self.emit("assign", vec![flag.clone(), Arg::Int(1)], span)?;
        self.emit("try_end", Vec::new(), span)?;
        self.emit("neq", vec![flag, Arg::Int(0)], span)
    }

    /// `not e`: one condition flips its `neg`; several are measured and the opposite is required.
    fn cond_not(&mut self, inner: &Expr, span: Span) -> Result<(), Error> {
        self.begin_block();
        let result = self.cond(inner);
        let mut ops = self.end_block();
        result?;
        if let Some(mut last) = ops.pop() {
            if self.can_fail(&last) && ops.iter().all(|op| !self.can_fail(op)) {
                last.neg = !last.neg;
                for op in ops {
                    self.push(op);
                }
                self.push(last);
                return Ok(());
            }
            ops.push(last);
        }
        let flag = self.temp();
        self.emit("assign", vec![flag.clone(), Arg::Int(0)], span)?;
        self.emit("try_begin", Vec::new(), span)?;
        for op in ops {
            self.push(op);
        }
        self.emit("assign", vec![flag.clone(), Arg::Int(1)], span)?;
        self.emit("try_end", Vec::new(), span)?;
        self.emit("eq", vec![flag, Arg::Int(0)], span)
    }

    // ---- property entries ---------------------------------------------------------------------

    /// Emits the property's condition, if the call names one; `false` when it does not.
    fn cond_entry(&mut self, call: &Call) -> Result<bool, Error> {
        if let Some(call) = self.player_call(call)? {
            return self.cond_entry(&call);
        }
        let parts: Vec<String> = call.callee.parts.iter().map(|part| part.text.clone()).collect();
        let Some(hit) = self.find_property(&parts, Some(call.args.len())) else {
            return Ok(false);
        };
        if self.data.properties[hit.prop].cond.is_empty() {
            return Ok(false);
        }
        let (prop, args) = self.resolve_call(call)?;
        let subst = Subst { object: Some(&call.callee), value: None, args };
        self.emit_steps(&prop.cond, &subst, call.span)?;
        Ok(true)
    }

    /// The property a call names, with its arguments.
    fn resolve_call(&mut self, call: &Call) -> Result<(Property, Vec<(String, SubArg)>), Error> {
        let parts: Vec<String> = call.callee.parts.iter().map(|part| part.text.clone()).collect();
        let Some(hit) = self.find_property(&parts, Some(call.args.len())) else {
            // `var display: ui` hides the kit's `display.message(…)`: say so instead of a bare "unknown".
            let head = &parts[0];
            let own = self.local(head).is_some()
                || self.global_kinds.contains_key(&(self.feature.clone(), head.clone()))
                || self.globals.contains_key(&(self.feature.clone(), head.clone()));
            let kit_word = self.data.properties.iter().any(|prop| prop.path.split('.').next() == Some(head.as_str()));
            if own && kit_word && parts.len() >= 2 {
                return Err(self.error(
                    call.span,
                    &format!(
                        "'{head}' is a name of yours here, so `{}` looks for one of its properties; the kit's `{head}.{}` is hidden by it: give your '{head}' another name",
                        parts.join("."),
                        parts[1..].join(".")
                    ),
                ));
            }
            return Err(self.error(call.span, &format!("unknown property '{}()'{}", parts.join("."), self.suggest(&parts))));
        };
        let prop = self.data.properties[hit.prop].clone();
        let args = self.call_bindings(&prop, &call.args, call.span)?;
        Ok((prop, args))
    }

    /// Binds call arguments to the placeholders of the pattern; a bare name stays a name (`key.held(alt)`).
    fn call_bindings(
        &mut self,
        prop: &Property,
        args: &[Expr],
        span: Span,
    ) -> Result<Vec<(String, SubArg)>, Error> {
        let names = placeholders(&prop.path);
        if names.len() != args.len() {
            return Err(self.error(
                span,
                &format!("'{}' takes {} argument(s)", prop.path, names.len()),
            ));
        }
        let mut out = Vec::with_capacity(names.len());
        let prev_pins = self.pos_pins.len();
        let result = (|| -> Result<(), Error> {
            for (name, arg) in names.into_iter().zip(args) {
                if prop.kit {
                    // A kit action's parameter takes the engine's own value: an id as it is, a number in
                    // whole units, a text through a string register (CORE-v0 §4).
                    let value = match (kit::param_unit(&name), arg) {
                        ("position", other) => {
                            let pos = self.position_value(other, span)?;
                            if let Arg::Name(reg) = &pos {
                                self.pos_pins.push(reg.clone());
                            }
                            pos
                        }
                        ("text", other) => {
                            let value = self.expr(other)?;
                            self.unit_value(value, Some("text"), span)?
                        }
                        ("fixed", other) => self.expr(other)?,
                        (_, Expr::Path(path)) => self.value_path_in(path, true)?,
                        (_, other) => self.engine_value(other)?,
                    };
                    out.push((name, SubArg::Arg(value)));
                    continue;
                }
                let sub = match arg {
                    Expr::Path(path) if path.parts.len() == 1 && self.is_bare_name(&path.parts[0].text) => {
                        let text = path.parts[0].text.clone();
                        SubArg::Name(prop.aliases.get(&text).cloned().unwrap_or(text))
                    }
                    other => SubArg::Arg(self.expr(other)?),
                };
                out.push((name, sub));
            }
            Ok(())
        })();
        self.pos_pins.truncate(prev_pins);
        result?;
        Ok(out)
    }

    /// A name that stands for itself (not a local, a global or a constant of this feature).
    fn is_bare_name(&self, name: &str) -> bool {
        let key = (self.feature.clone(), name.to_owned());
        self.local(name).is_none() && !self.globals.contains_key(&key) && !self.consts.contains_key(&key)
    }

    /// The entry whose pattern names the path's last part, with the pattern's other parts ending the object
    /// (`player.agent.speed` matches `agent.speed`). A longer pattern wins.
    fn find_property(&self, parts: &[String], arity: Option<usize>) -> Option<Hit> {
        let last = parts.last()?;
        let object = &self.kind_words(&parts[..parts.len() - 1]);
        let mut best: Option<(usize, usize)> = None;
        for (index, prop) in self.data.properties.iter().enumerate() {
            let pattern: Vec<&str> = prop.path.split('.').collect();
            let (name, count) = match pattern.last() {
                Some(last) => match call_signature(last) {
                    Some((name, count)) => (name, count),
                    None => ((*last).to_owned(), 0),
                },
                None => continue,
            };
            if name != *last {
                continue;
            }
            match arity {
                Some(arity) if arity != count => continue,
                // A value or a place never matches a call pattern (`scene.jump({entry_no})`).
                None if pattern.last().is_some_and(|last| last.contains('(')) => continue,
                _ => {}
            }
            let prefix = &pattern[..pattern.len() - 1];
            if prefix.len() > object.len() {
                continue;
            }
            let tail = &object[object.len() - prefix.len()..];
            // `troop.player.name` matches `troop.name`: the object is a kit thing, and only the words of its
            // own kind apply to it (`player.face_keys` is a multiplayer player's, not `troop.player`'s).
            let matches = if object.len() == 2 && self.record_ref(object).is_some() {
                prefix.len() == 1 && object[0] == prefix[0]
            } else {
                prefix.iter().zip(tail).all(|(a, b)| *a == b.as_str())
            };
            if !matches {
                continue;
            }
            if best.is_none_or(|(_, len)| pattern.len() > len) {
                best = Some((index, pattern.len()));
            }
        }
        best.map(|(prop, _)| Hit { prop })
    }

    /// Emits the operations of a property entry.
    fn emit_steps(&mut self, steps: &[Step], subst: &Subst, span: Span) -> Result<(), Error> {
        for step in steps {
            let mut args = Vec::with_capacity(step.args.len());
            for token in &step.args {
                args.push(self.template(token, subst, span)?);
            }
            self.emit(&step.op, args, span)?;
        }
        Ok(())
    }

    /// One template argument: a whole placeholder substitutes a value or a name, otherwise the text is
    /// filled in (`key_{key}` → `key_left_alt`).
    fn template(&mut self, token: &str, subst: &Subst, span: Span) -> Result<Arg, Error> {
        if let Some(name) = whole_placeholder(token) {
            if name == "object" {
                return match subst.object {
                    Some(path) => self.object_of(path),
                    None => Err(self.error(span, "this entry needs an object in front of the property")),
                };
            }
            if let Some(arg) = subst.arg(name) {
                return Ok(arg.clone());
            }
            if let Some(text) = subst.text(name) {
                return self.literal(text, span);
            }
            return Err(self.error(span, &format!("'{{{name}}}' is not available here")));
        }
        let name = substitute_text(token, subst).map_err(|missing| {
            self.error(span, &format!("'{{{missing}}}' cannot be written inside a name"))
        })?;
        self.literal(&name, span)
    }

    /// A literal template argument: `@text` (a quick string), a global (`$uw_x`), a number, or an atlas name.
    fn literal(&mut self, token: &str, span: Span) -> Result<Arg, Error> {
        if token.starts_with('@') {
            return Ok(Arg::Text(token.to_owned())); // a quick string keeps its `@`, like `text_value`
        }
        if let Some(name) = token.strip_prefix('$') {
            if token == time::CLOCK_MS {
                self.mission_clock = true; // `mission.time` reads the saved clock: keep it moving
            }
            return Ok(Arg::Global(format!("${name}")));
        }
        if let Ok(number) = token.parse::<i64>() {
            return Ok(Arg::Int(number));
        }
        if self.atlas.constant(token).is_some() || self.atlas.entry_by_id(token).is_some() {
            return Ok(Arg::Name(token.to_owned()));
        }
        Err(self.error(span, &format!("the atlas has no '{token}'")))
    }

    /// A UW value in the unit the property declares (CORE-v0 §4).
    fn unit_value(&mut self, value: Arg, unit: Option<&str>, span: Span) -> Result<Arg, Error> {
        match unit {
            // The engine counts whole units; UW numbers are thousandths.
            Some("int") => match value {
                Arg::Int(milli) => Ok(Arg::Int(milli / 1000)),
                other => {
                    let temp = self.temp();
                    self.emit("store_div", vec![temp.clone(), other, Arg::Int(1000)], span)?;
                    Ok(temp)
                }
            },
            // A text goes in through one of the compiler's string registers: every kit operation that reads
            // a string reads a register (`troop_set_face_keys` reads nothing else in Native).
            Some("text") => match value {
                Arg::Text(text) => {
                    let reg = self.str_reg();
                    self.emit("str_store_string", vec![reg.clone(), Arg::Text(text)], span)?;
                    Ok(reg)
                }
                other => Ok(other),
            },
            // A percent is the number as written; a thing's id and a fixed-point number go in as they are.
            Some("percent" | "id" | "fixed") | None => Ok(value),
            Some(other) => {
                Err(self.error(span, &format!("unknown unit '{other}' (int, percent or text)")))
            }
        }
    }
}

/// The kind of a local that names a position register (`let p = player.agent.position`).
const POSITION_KIND: &str = "position";

/// First of the compiler's own position registers (`pos56..pos62`; `pos63` is reserved by Native)
/// and how many are in the pool.
const POS_REG_FIRST: usize = 56;
const POS_REGS: usize = 7;

/// The `slots.lock` tables (`[new_<table>]`) that number the records the build appends to a kit table.
const APPENDED_LOCK: &str = "new_";

/// The `slots.lock` tables (`[list_end_<kind>]`) that record exclusive end slots for declared lists.
const LIST_END_LOCK: &str = "list_end_";

/// The hidden troop (without `trp_`) that holds every feature list (`list_holder`).
const LIST_STORE: &str = "uwstore";

/// The numbering a field of `kind` shares: a town, castle or village is a party (one slot array per party).
fn slot_space(kind: &str) -> &str {
    match kind {
        "town" | "castle" | "village" => "party",
        other => other,
    }
}

/// The kit's slot constant families (`slot_<family>_*`) that live on objects of a slot space.
fn slot_families(space: &str) -> Vec<&str> {
    match space {
        "party" => vec!["party", "town", "center", "village", "castle", "cattle"],
        "troop" => vec!["troop", "lady", "lord"],
        other => vec![other],
    }
}

/// The troop id (without `trp_`) holding the text variable locked as `<feature>_<name>`.
fn text_record(lock_name: &str) -> String {
    format!("uwtext_{lock_name}")
}

/// First of the registers a text's numbers go through (`reg52..reg59`: unused by Native's module files).
const TEXT_REG_FIRST: u8 = 52;
/// How many numbers one text can show.
const TEXT_REGS: usize = 8;

/// A text value: a quick string or one of the string registers.
fn is_text_arg(arg: &Arg) -> bool {
    match arg {
        Arg::Text(_) => true,
        Arg::Name(name) => is_str_reg(name),
        _ => false,
    }
}

/// `s0`..`s67`: a string register name.
fn is_str_reg(name: &str) -> bool {
    name.strip_prefix('s').is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

/// The local an early `return` sets (see `stmts_guarded`).
const RET_FLAG: &str = ":_uw_ret";

/// True when a `return` sits inside this statement's own blocks (an `if` or `for` body), so it can stop the
/// function before the statements after it.
fn stmt_returns_inside(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::If { then, otherwise, .. } => block_returns(then) || otherwise.as_ref().is_some_and(block_returns),
        Stmt::For { body, .. } => block_returns(body),
        _ => false,
    }
}

/// True when any `return` (with or without a value) is inside `body`.
fn block_returns(body: &Block) -> bool {
    body.iter().any(|stmt| matches!(stmt, Stmt::Return { .. }) || stmt_returns_inside(stmt))
}

fn stmt_span(stmt: &Stmt) -> Span {
    match stmt {
        Stmt::If { span, .. } | Stmt::For { span, .. } | Stmt::Return { span, .. } => *span,
        _ => Span::default(),
    }
}

/// True when any path inside `body` returns a value (`return <expr>`).
fn block_returns_value(body: &Block) -> bool {
    body.iter().any(|stmt| match stmt {
        Stmt::Return { value: Some(_), .. } => true,
        Stmt::If { then, otherwise, .. } => {
            block_returns_value(then) || otherwise.as_ref().is_some_and(block_returns_value)
        }
        Stmt::For { body, .. } => block_returns_value(body),
        _ => false,
    })
}

const FOR_HELP: &str =
    "`for` goes over a range (`for i in 0..10`) or every object of a kind (`for a in agent`, `for t in troop`), filtered with `where`";

/// Levenshtein distance between two words (for "did you mean").
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = if ca == *cb { prev } else { 1 + prev.min(row[j]).min(row[j + 1]) };
            prev = cur;
        }
    }
    row[b.len()]
}

/// The kind word of an atlas table: its singular (`parties` → `party`, `meshes` → `mesh`, `troops` → `troop`).
pub fn singular(table: &str) -> String {
    if let Some(stem) = table.strip_suffix("ies") {
        return format!("{stem}y");
    }
    for ending in ["ches", "shes", "sses"] {
        if table.ends_with(ending) {
            return table[..table.len() - 2].to_owned();
        }
    }
    table.strip_suffix('s').unwrap_or(table).to_owned()
}

/// `name` and the number of arguments of a call pattern (`held({key})` → `held`, 1).
fn call_signature(pattern: &str) -> Option<(String, usize)> {
    let (name, inner) = pattern.split_once('(')?;
    let inner = inner.strip_suffix(')')?;
    let count = if inner.trim().is_empty() { 0 } else { inner.split(',').count() };
    Some((name.to_owned(), count))
}

/// The placeholder names of a pattern's last part, in order (`key.held({key})` → `["key"]`).
fn placeholders(pattern: &str) -> Vec<String> {
    let Some(last) = pattern.rsplit('.').next() else { return Vec::new() };
    let Some((_, inner)) = last.split_once('(') else { return Vec::new() };
    inner
        .trim_end_matches(')')
        .split(',')
        .map(|part| part.trim().trim_start_matches('{').trim_end_matches('}').to_owned())
        .filter(|name| !name.is_empty())
        .collect()
}

/// `{name}` when the whole token is one placeholder.
fn whole_placeholder(token: &str) -> Option<&str> {
    let inner = token.strip_prefix('{')?.strip_suffix('}')?;
    if inner.contains('{') || inner.contains('}') {
        return None;
    }
    Some(inner.trim())
}

/// Fills `{name}` inside a name; the error carries the missing placeholder.
fn substitute_text(token: &str, subst: &Subst) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = token;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('}') else {
            return Err(rest[open..].trim_matches('{').to_owned());
        };
        let name = rest[open + 1..open + close].trim();
        match subst.text(name) {
            Some(text) => out.push_str(text),
            None => return Err(name.to_owned()),
        }
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

fn dotted(path: &Path) -> String {
    path.parts.iter().map(|part| part.text.as_str()).collect::<Vec<_>>().join(".")
}
