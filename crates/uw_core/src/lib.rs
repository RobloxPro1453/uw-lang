//! UW core language v0.
//!
//! Pipeline: `parse` (source → [`ast::File`]) → `lower` (files → [`Lowered`]: Native operations and the
//! generated infrastructure) → the build writes [`Lowered`] into the kit's module files.
//!
//! Rule of the crate: no feature-specific code. A general verb or property is data in
//! `kit-meta/core/*.toml` or the generated easy vocabulary `kit-meta/easy/*.json`; the compiler only knows
//! the language's fixed constructs.

pub mod ast;
pub mod check;
pub mod error;
pub mod flows_lock;
pub mod lex;
pub mod lower;
pub mod modules;
pub mod native;
pub mod native_lock;
pub mod parse;
pub mod pascal;
pub mod project;
pub mod regalloc;
pub mod slots;
pub mod ty;
pub mod uir;
pub mod view;
pub mod view_f3;
pub mod view_f4;
pub mod view_f5;
pub mod view_f6;
pub mod view_f7;
pub mod view_h1;
pub mod view_text;

pub use parse::parse;

/// One Native operation, written the way the kit's Python writes it (`(agent_set_speed_modifier, ":a", 150)`).
#[derive(Debug, Clone, PartialEq)]
pub struct Op {
    /// Operation name from header_operations.py, with `neg|` / `this_or_next|` written as flags below.
    pub name: String,
    pub args: Vec<Arg>,
    pub neg: bool,
    pub this_or_next: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    Int(i64),
    /// `":name"` script/trigger local.
    Local(String),
    /// `"$name"` global variable.
    Global(String),
    /// `reg0` … register.
    Reg(u8),
    /// A kit reference or constant written by name (`"p_town_6"`, `"trp_player"`, `key_left_alt`,
    /// `slot_town_lord`, `"script_uw_mission_frame"`). Never invented: resolved from the atlas.
    Name(String),
    /// The index of a UW script (`"script_uw_probe_double"`), carried as a function
    /// value: the bridge resolves it to the script's place in the final scripts list.
    ScriptIndex(String),
    /// Quick string (`"@Stamina"`) or string register text.
    Text(String),
}

/// A trigger added to mission templates.
#[derive(Debug, Clone, PartialEq)]
pub struct MissionTrigger {
    /// Interval (`0` = every frame) or a `ti_*` event name such as `ti_on_agent_spawn`.
    pub when: TriggerWhen,
    pub conditions: Vec<Op>,
    pub body: Vec<Op>,
    /// Which mission templates receive it.
    pub target: MissionTarget,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TriggerWhen {
    Interval(f64),
    Event(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum MissionTarget {
    /// Every mission template whose groups include the player (the build decides from the atlas).
    WithPlayer,
    Named(Vec<String>),
}

/// A simple trigger added to `module_simple_triggers` (interval in game hours).
#[derive(Debug, Clone, PartialEq)]
pub struct SimpleTrigger {
    pub interval: f64,
    /// An event simple trigger (`on simple_trigger.<event>`): the kit's `ti_*`
    /// constant written where the interval stands (the deprecated
    /// `ti_on_party_encounter`/`ti_simulate_battle`/`ti_on_switch_to_map`).
    /// `interval` is unused then.
    pub event: Option<String>,
    pub body: Vec<Op>,
}

/// How a scheduled block runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduleKind {
    /// `every`: again and again, `period` clock ticks apart (hours or milliseconds).
    Every { period: i64 },
    /// `after`: once, when due.
    After,
    /// `while`: every frame of a mission.
    Continuous,
}

/// One block a hidden dispatcher runs, for the cost report ([`lower::time::report`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Scheduled {
    pub file: String,
    pub line: u32,
    pub clock: ast::Clock,
    /// `every 6 hours`, `after 3 days as truce_end`, `while …`.
    pub what: String,
    pub kind: ScheduleKind,
    /// First run offset in clock ticks (`every` only).
    pub phase: i64,
    /// Operations the block runs when it is due (counted statically, loops once).
    pub ops: usize,
}

/// A presentation the build adds (`prsnt_<name>`).
#[derive(Debug, Clone, PartialEq)]
pub struct Presentation {
    pub name: String,
    /// Flag names, e.g. `prsntf_read_only`.
    pub flags: Vec<String>,
    pub mesh: Option<String>,
    pub on_load: Vec<Op>,
    pub on_run: Vec<Op>,
    /// Other presentation triggers: (`ti_on_presentation_event_state_change`, body), …
    pub others: Vec<(String, Vec<Op>)>,
}

/// A game menu the build adds (`mnu_<name>`): its text (engine-filled `{reg}`/`{s}` holes), the operations
/// that run when it opens (they fill the holes first), and its options.
#[derive(Debug, Clone, PartialEq)]
pub struct Menu {
    pub name: String,
    pub text: String,
    /// The kit's packed menu-flags word (menu record field 1, `kit-meta/records/menus.toml`: the `mnf_*`
    /// flags in the low 32 bits and the text colour in the high 32 bits, the kit's `menu_text_color(c) = c << 32`).
    /// `0` when the menu writes no `flags` field.
    pub flags: u64,
    /// The kit record's mesh-name field (field 3): the mesh's reference (`mesh_pic_camp`), or `"none"` — the
    /// kit's own unused value (`module_game_menus.py`: "Must be the string \"none\"") — when the menu writes
    /// no `mesh_name` field.
    pub mesh: String,
    pub enter: Vec<Op>,
    pub options: Vec<MenuOpt>,
}

/// One menu option (`mno_<id>`): shown while `condition` holds (it also fills the text's holes), runs `consequence`.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuOpt {
    pub id: String,
    pub text: String,
    pub condition: Vec<Op>,
    pub consequence: Vec<Op>,
    /// Where the option goes in a kit menu's list (ROADMAP E4); [`OptionPlace::End`] for the always-end
    /// spellings (`extend`, an option of one's own `menu`). Meaningful only for options added to a kit
    /// menu (`Lowered::menu_options`); the build maps it to `uw_check::OptionPlace` unchanged.
    pub place: OptionPlace,
}

/// Where an option added to a kit menu goes: the end, or after/before the named existing option (the
/// anchor's bare name, as the kit writes it, e.g. `camp_action`). The lowered twin of
/// `ast::OptionPlace` (which still carries the written path) and of `uw_check::OptionPlace`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum OptionPlace {
    /// Appended after the menu's own options (nothing written).
    #[default]
    End,
    /// Right behind the anchor option.
    After(String),
    /// Right in front of the anchor option.
    Before(String),
}

/// One dialog line the build adds (`talk`/`reply`), in front of the kit's lines of state `from`.
#[derive(Debug, Clone, PartialEq)]
pub struct DialogLine {
    /// True for the player's line (`reply`).
    pub player: bool,
    pub from: String,
    pub to: String,
    pub text: String,
    pub condition: Vec<Op>,
    pub consequence: Vec<Op>,
    /// `features/x.uw:12`, for the patch header.
    pub origin: String,
}

/// One change `override` makes to a Native entry (ROADMAP E11): where, what, and the source line.
#[derive(Debug, Clone, PartialEq)]
pub struct NativeEdit {
    pub at: EditAt,
    pub change: EditChange,
    /// `features/x.uw:12`.
    pub origin: String,
}

/// The Native entry an [`NativeEdit`] changes.
#[derive(Debug, Clone, PartialEq)]
pub enum EditAt {
    /// A named entry of a kit table (`menus` `camp`): `table` is the atlas table, `name` the entry's bare name
    /// (`name#n` when the kit repeats it).
    Entry { table: String, name: String },
    /// The `n`-th (from 0) Native line of dialog state `state`, in the kit's order (K8 `dialog.<state>[n]`).
    Line { state: String, n: usize },
    /// The `index`-th (from 0) entry of an unnamed table (`triggers`, `simple_triggers`) in list order.
    Indexed { table: String, index: usize },
}

/// What an [`NativeEdit`] does. `path` is the field index from the entry down (a script's body is `[1]`, a menu's
/// enter block is `[4]`, the consequence of its 3rd option `[5, 2, 3]`, a dialog line's condition `[2]`).
#[derive(Debug, Clone, PartialEq)]
pub enum EditChange {
    /// The operation block at `path` replaced, or `ops` put in front of / after it (`native()` wrap).
    Ops {
        path: Vec<usize>,
        how: BlockEdit,
        ops: Vec<Op>,
    },
    /// `override … when c { … }`: runs `body` when `cond` holds, else Native's own block at `path`
    /// (`try_begin, <cond>, try_begin, <body>, try_end, else_try, <Native>, try_end`). Applied before wraps
    /// (`Prepend`/`Append`) and listeners so wraps run around both branches; locked by `native.lock`. When
    /// `keep_reg0` is true (the condition calls a UW function, which writes `reg0`), `reg0` is saved
    /// before `try_begin` and restored before both `body` and Native's block.
    Conditional {
        path: Vec<usize>,
        cond: Vec<Op>,
        body: Vec<Op>,
        keep_reg0: bool,
    },
    /// The text field at `path` set.
    Text { path: Vec<usize>, text: String },
    /// A whole record replaced in place: `body` is the record layout as written (kit-meta/records), checked and
    /// copied from the Native record by the record layer, like a `new` record. `kind` is the written kind.
    Record { kind: String, body: String },
}

/// How an operation block is changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockEdit {
    Replace,
    Prepend,
    Append,
}

/// A new record (`new troop x like y { … }`), checked and copied by the record layer (`uw_check`, kit-meta/records).
#[derive(Debug, Clone, PartialEq)]
pub struct NewRecord {
    pub kind: String,
    /// The kit table it goes to (`troops`, `parties`, …).
    pub table: String,
    pub id: String,
    pub like: String,
    /// The fields in the kit's record layout, as written.
    pub body: String,
    /// `features/x.uw:12`.
    pub origin: String,
}

/// Where a script the build adds (`uw_<feature>_<name>`) comes from, for `uw log`: the file as shown
/// (`features/x.uw`), the `fn` line, and per operation of the script (in the kit's order) its name and
/// UW source line (0 when the operation has no line of its own).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScriptOrigin {
    pub script: String,
    pub file: String,
    pub line: u32,
    pub ops: Vec<(String, u32)>,
}

/// One lowered flow's structure (ROADMAP D3k-d/D4k-d): the state-structure
/// fingerprint the save lock (`flows.lock`) keys generations on, plus the
/// shape facts the per-flow report line needs. Body-only edits keep the
/// fingerprint; structural edits change it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowMeta {
    pub feature: String,
    pub name: String,
    /// The handle's flow number in this build (declaration order).
    pub fid: i64,
    pub fingerprint: u64,
    pub states: usize,
    /// The clocks this flow's time waits run on (empty for event/condition-only flows).
    pub clocks: std::collections::BTreeSet<crate::ast::Clock>,
}

/// Everything a set of UW core files turns into.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lowered {
    /// Operations appended to the end of an existing Native script (`game_start`).
    pub script_appends: Vec<(String, Vec<Op>)>,
    /// Operations put in front of an existing Native script's body (the `before` part of an
    /// `override script.x { …; native(); … }` wrap).
    pub script_prepends: Vec<(String, Vec<Op>)>,
    /// Operations appended to the enter block of an existing Native menu (`on menu.start_game_0.enter`), per
    /// menu name without its `mnu_` tag, in source order.
    pub menu_appends: Vec<(String, Vec<Op>)>,
    /// New scripts (`uw_mission_frame`, user `fn`s as `uw_<feature>_<name>`).
    pub scripts: Vec<(String, Vec<Op>)>,
    pub mission_triggers: Vec<MissionTrigger>,
    /// Hidden campaign triggers (the game-clock dispatcher: at most one).
    pub simple_triggers: Vec<SimpleTrigger>,
    /// Every block the dispatchers run, for the cost report.
    pub schedule: Vec<Scheduled>,
    pub presentations: Vec<Presentation>,
    /// Native scripts whose whole body is replaced (`override script.x`), as (`scripts`, id, new ops or None to empty
    /// it); every other Native entry is changed through `native_edits`.
    pub overrides: Vec<(String, String, Option<Vec<Op>>)>,
    /// Native menus, menu options, dialog lines and records changed by `override` (ROADMAP E11), in source order:
    /// each a field of one entry set, replaced or wrapped. The same few edits serve every table.
    pub native_edits: Vec<NativeEdit>,
    /// The slot lock after this build: the one given in plus every new field (write it back).
    pub slot_lock: slots::SlotLock,
    /// The flows lock after this build: the one given in (via `CoreData`) plus every fid
    /// allocated now (write it back, grown with the fingerprints in `flows`).
    pub flows_lock: flows_lock::FlowsLock,
    /// Every flow (`fn` used with `wait`/`start`) with its state structure, in fid order.
    pub flows: Vec<FlowMeta>,
    /// Each lowered file's feature name → its engine-name part (`ast::File::module`), the `<module>`
    /// in the generated `uw_<module>_<name>` scripts and `$uw_<module>_<name>` globals. Recorded from
    /// the files lowering actually saw, never guessed back from `slot_lock`.
    pub modules: std::collections::BTreeMap<String, String>,
    /// Every record the build appends to a kit table, as (table, id without its tag), in `slots.lock` order
    /// (`[new_<table>]`): the hidden troops of text variables (`uwtext_<feature>_<name>`) and the `new` records.
    /// Records are numbered by place and a saved game keeps those numbers, so a table only grows at its end and
    /// one that was removed keeps its place.
    pub appended: Vec<(String, String)>,
    /// Menus the build adds (`menu NAME { … }`).
    pub menus: Vec<Menu>,
    /// Options added to kit menus (`extend menu.camp { option … }`): (menu name without `mnu_`, option).
    pub menu_options: Vec<(String, MenuOpt)>,
    /// Dialog lines (`talk`/`reply`), in source order.
    pub dialog_lines: Vec<DialogLine>,
    /// New records (`new <kind> <id> like …`).
    pub new_records: Vec<NewRecord>,
    /// Triggers added to scene prop records (`on scene_prop.<name>.<event>`): (record name without `spr_`, the kit's
    /// `ti_on_scene_prop_*`, body). The kit runs these only from a scene prop's own trigger list.
    pub scene_prop_triggers: Vec<(String, String, Vec<Op>)>,
    /// Triggers added to item records (`on item.<name>.<event>`): (record name without `itm_`, the kit's
    /// `ti_on_*`, body). The kit runs these from the item's own trigger list (`module_items.py` field 9).
    pub item_triggers: Vec<(String, String, Vec<Op>)>,
    /// Triggers added to map icon records (`on map_icon.<name>.init`): (record name without `icon_`, the kit's
    /// `ti_on_init_map_icon`, body). The kit runs these from the icon's own trigger list.
    pub map_icon_triggers: Vec<(String, String, Vec<Op>)>,
    /// Things that build but deserve a look (a field still in `slots.lock` but no longer declared).
    pub warnings: Vec<Error>,
    /// The source of every user `fn` script, for mapping the game's script errors back (`uw log`).
    pub script_origins: Vec<ScriptOrigin>,
}

/// Runs `f` on a thread with a 64 MiB stack, so the recursive checker/lowering walks can
/// handle the deepest tree the parser will build (`MAX_EXPR_DEPTH`, composed inside nested
/// blocks) without a stack overflow — on a default 2 MiB thread the lowering walk overflowed
/// between depth 350 and 400, and a stack overflow is a process abort, not a diagnostic. If
/// the thread cannot be spawned, `f` runs inline on the caller's stack. A panic inside `f`
/// propagates to the caller unchanged.
pub(crate) fn run_on_big_stack<T>(f: impl FnOnce() -> T + Send) -> T
where
    T: Send,
{
    // The closure sits in a shared cell so the spawn-failure fallback can still run it inline
    // (a plain `spawn(f)` moves `f` even when spawning fails): the scoped thread only borrows
    // the cell, and `take()` inside the worker is what makes the fallback unreachable after a run.
    let cell = std::sync::Arc::new(std::sync::Mutex::new(Some(f)));
    let worker = {
        let cell = std::sync::Arc::clone(&cell);
        move || {
            let fun = cell.lock().unwrap().take().expect("the big-stack closure runs once");
            fun()
        }
    };
    std::thread::scope(|scope| {
        match std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(scope, worker) {
            Ok(handle) => handle.join().unwrap_or_else(|payload| std::panic::resume_unwind(payload)),
            Err(_) => {
                let fun = cell.lock().unwrap().take().expect("a failed spawn never ran the closure");
                fun()
            }
        }
    })
}

/// A message with its place (`features/sprint.uw:3: …`). The first line of `message` is the error; any
/// further lines are suggestions (`did you mean …`), which the build prints as `help:` lines.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Error {
    pub file: String,
    pub line: u32,
    pub message: String,
    /// Byte range in the file's text the error points at, when known (the build draws `^^^` under it).
    pub span: Option<(usize, usize)>,
    /// Catalog code when this error is a catalogued one (`""` = uncodified, printed plain).
    /// The checker produces `uw_diag::Diagnostic`s; lowering errors carry a code only where
    /// a catalogued meaning exists (first: regalloc's E5 register-lifetime reports).
    pub code: &'static str,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}: {}", self.file, self.line, self.message)
    }
}
