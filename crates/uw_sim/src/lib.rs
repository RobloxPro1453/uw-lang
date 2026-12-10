//! Offline Module System operation simulator (ROADMAP B0.7).
//!
//! Executes Module System operation lists without launching Mount & Blade: Warband.
//! Unknown operations return [`SimError::UnsupportedOp`] instead of passing silently.

use std::collections::BTreeMap;
use std::fmt as stdfmt;

pub mod fmt_str {
    pub use crate::str_fmt::format_string;
}
#[path = "fmt.rs"]
mod str_fmt;
mod ops;

pub use ops::supported_ops;

/// One Module System operation (`(assign, ":x", 5)`, `(neg|eq, reg0, 0)`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Op {
    pub name: String,
    pub args: Vec<Arg>,
    pub neg: bool,
    pub this_or_next: bool,
}

impl Op {
    pub fn new(name: impl Into<String>, args: Vec<Arg>) -> Self {
        Self { name: name.into(), args, neg: false, this_or_next: false }
    }

    pub fn neg(name: impl Into<String>, args: Vec<Arg>) -> Self {
        Self { name: name.into(), args, neg: true, this_or_next: false }
    }

    pub fn or(name: impl Into<String>, args: Vec<Arg>) -> Self {
        Self { name: name.into(), args, neg: false, this_or_next: true }
    }
}

/// Argument to a Module System operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arg {
    Int(i64),
    /// `":name"` script/trigger local variable.
    Local(String),
    /// `"$name"` global variable.
    Global(String),
    /// Numeric register `reg0..reg127`.
    Reg(u8),
    /// Symbolic kit/register name (`"s0"`, `"pos1"`, `"trp_player"`, `"script_foo"`, …).
    Name(String),
    /// Quick string (`"@Hello {reg0}"`) or literal text.
    Text(String),
}

/// Position register state stored in exact micrometers (1 m = 1_000_000 µm) to avoid
/// floating-point rounding drift across `set_fixed_point_multiplier` values.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pos {
    pub x_um: i64,
    pub y_um: i64,
    pub z_um: i64,
    pub rot_z_deg: i64,
}

/// Entity table owning a slot value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlotSpace {
    Troop,
    Party,
    Agent,
    Faction,
    Item,
    Scene,
}

/// Runtime error raised by the simulator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimError {
    UnsupportedOp(String),
    UnknownScript(String),
    BadArity { op: String, expected: &'static str, got: usize },
    BadTarget { op: String, arg: String },
    DivisionByZero { op: String },
    UnbalancedBlock { op: String, pc: usize },
    StepLimitExceeded(usize),
    CallDepthExceeded(usize),
}

impl stdfmt::Display for SimError {
    fn fmt(&self, f: &mut stdfmt::Formatter<'_>) -> stdfmt::Result {
        match self {
            SimError::UnsupportedOp(op) => write!(f, "unsupported op {op}"),
            SimError::UnknownScript(s) => write!(f, "unknown script '{s}'"),
            SimError::BadArity { op, expected, got } => {
                write!(f, "op '{op}' expects {expected} args, got {got}")
            }
            SimError::BadTarget { op, arg } => write!(f, "op '{op}' cannot write to {arg}"),
            SimError::DivisionByZero { op } => write!(f, "division by zero in '{op}'"),
            SimError::UnbalancedBlock { op, pc } => {
                write!(f, "unbalanced block op '{op}' at index {pc}")
            }
            SimError::StepLimitExceeded(limit) => write!(f, "step limit exceeded ({limit})"),
            SimError::CallDepthExceeded(limit) => write!(f, "call depth limit exceeded ({limit})"),
        }
    }
}

impl std::error::Error for SimError {}

/// Warband Module System virtual machine.
#[derive(Debug, Clone)]
pub struct Vm {
    pub scripts: BTreeMap<String, Vec<Op>>,
    pub globals: BTreeMap<String, i64>,
    pub regs: [i64; 128],
    pub strings: Vec<String>,
    pub positions: [Pos; 128],
    pub slots: BTreeMap<(SlotSpace, i64, i64), i64>,
    pub agents: Vec<i64>,
    pub parties: Vec<i64>,
    pub troop_names: BTreeMap<i64, String>,
    pub party_names: BTreeMap<i64, String>,
    pub agent_names: BTreeMap<i64, String>,
    pub named_ids: BTreeMap<String, i64>,
    next_auto_id: i64,
    pub fixed_point_multiplier: i64,
    pub trigger_result: i64,
    pub trigger_params: Vec<i64>,
    /// The text a `-> text` engine hook gives its caller (`set_result_string`).
    pub result_string: String,
    pub current_hours: i64,
    pub time_of_day: i64,
    /// The three mission timers (kit timers a/b/c), each in milliseconds since the
    /// mission began or since its own `reset_mission_timer_<t>` last ran. The lowered
    /// mission dispatcher reads timer c (`store_mission_timer_c_msec`, `lower/time.rs`).
    pub mission_timer_a_msec: i64,
    pub mission_timer_b_msec: i64,
    pub mission_timer_c_msec: i64,
    pub messages: Vec<(String, i64)>,
    /// The menu the last `jump_to_menu` opened (`None` until the first jump, and
    /// again after `change_screen_return` closes the menu screen).
    pub current_menu: Option<i64>,
    /// Set by `change_screen_return`: the menu screen asked to return to the
    /// previous screen. A later `jump_to_menu` clears it again.
    pub screen_returned: bool,
    /// The last `set_game_menu_tableau_mesh` call: tableau material id, the value
    /// passed to it, a snapshot of the position register it read, and that
    /// register's number. All zero/`Pos::default()` until the first call.
    pub menu_tableau_material: i64,
    pub menu_tableau_value: i64,
    pub menu_tableau_position: Pos,
    pub menu_tableau_position_register: i64,
    pub step_limit: usize,
    pub call_depth_limit: usize,
    pub steps: usize,
}

impl Default for Vm {
    fn default() -> Self {
        Self::new()
    }
}

impl Vm {
    pub fn new() -> Self {
        let mut named_ids = BTreeMap::new();
        named_ids.insert("trp_player".to_owned(), 0);
        named_ids.insert("p_main_party".to_owned(), 0);
        Self {
            scripts: BTreeMap::new(),
            globals: BTreeMap::new(),
            regs: [0; 128],
            strings: vec![String::new(); 128],
            positions: [Pos::default(); 128],
            slots: BTreeMap::new(),
            agents: Vec::new(),
            parties: Vec::new(),
            troop_names: BTreeMap::new(),
            party_names: BTreeMap::new(),
            agent_names: BTreeMap::new(),
            named_ids,
            next_auto_id: 1000,
            fixed_point_multiplier: 1,
            trigger_result: 0,
            trigger_params: Vec::new(),
            result_string: String::new(),
            current_hours: 0,
            time_of_day: 6,
            mission_timer_a_msec: 0,
            mission_timer_b_msec: 0,
            mission_timer_c_msec: 0,
            messages: Vec::new(),
            current_menu: None,
            screen_returned: false,
            menu_tableau_material: 0,
            menu_tableau_value: 0,
            menu_tableau_position: Pos::default(),
            menu_tableau_position_register: 0,
            step_limit: 200_000,
            call_depth_limit: 64,
            steps: 0,
        }
    }

    /// Registers a script by bare name (e.g. `"uw_a_f"`); calling `"script_uw_a_f"` resolves it too.
    pub fn add_script(&mut self, name: impl Into<String>, ops: Vec<Op>) {
        let name = name.into();
        let bare = name.strip_prefix("script_").unwrap_or(&name).to_owned();
        self.scripts.insert(bare, ops);
    }

    /// Binds a symbolic kit name (`"trp_player"`, `"slot_foo"`) to a specific integer ID.
    pub fn bind_name(&mut self, name: impl Into<String>, id: i64) {
        self.named_ids.insert(name.into(), id);
    }

    /// Resolves a symbolic name to its integer ID, assigning a deterministic ID if unseen.
    pub fn resolve_name(&mut self, name: &str) -> i64 {
        if let Some(&id) = self.named_ids.get(name) {
            return id;
        }
        if let Ok(n) = name.parse::<i64>() {
            return n;
        }
        let id = self.next_auto_id;
        self.next_auto_id = self.next_auto_id.wrapping_add(1);
        self.named_ids.insert(name.to_owned(), id);
        id
    }

    /// Reads a global variable (`"$x"` or `"x"`), defaulting to 0.
    pub fn global(&self, name: &str) -> i64 {
        let key = if name.starts_with('$') { name.to_owned() } else { format!("${name}") };
        self.globals.get(&key).copied().unwrap_or(0)
    }

    /// Sets a global variable (`"$x"` or `"x"`).
    pub fn set_global(&mut self, name: &str, value: i64) {
        let key = if name.starts_with('$') { name.to_owned() } else { format!("${name}") };
        self.globals.insert(key, value);
    }

    /// Reads a slot value, defaulting to 0.
    pub fn slot(&self, space: SlotSpace, entity: i64, slot_no: i64) -> i64 {
        self.slots.get(&(space, entity, slot_no)).copied().unwrap_or(0)
    }

    /// Sets a slot value.
    pub fn set_slot(&mut self, space: SlotSpace, entity: i64, slot_no: i64, value: i64) {
        self.slots.insert((space, entity, slot_no), value);
    }

    /// Advances every mission timer (a, b and c) by `ms` milliseconds, as mission frames
    /// passing would. A timer a script reset starts again from 0 from there, so advancing
    /// never touches the saved clock (`$uw_clock_ms`): the lowered mission dispatcher moves
    /// that one itself, by the delta between two frames.
    pub fn advance_mission_ms(&mut self, ms: i64) {
        self.mission_timer_a_msec = self.mission_timer_a_msec.wrapping_add(ms);
        self.mission_timer_b_msec = self.mission_timer_b_msec.wrapping_add(ms);
        self.mission_timer_c_msec = self.mission_timer_c_msec.wrapping_add(ms);
    }

    /// Advances the game clock by `hours` whole hours: `current_hours` grows and
    /// `time_of_day` wraps inside the day, the way the campaign clock does.
    pub fn advance_game_hours(&mut self, hours: i64) {
        self.current_hours = self.current_hours.wrapping_add(hours);
        self.time_of_day = self.time_of_day.wrapping_add(hours).rem_euclid(24);
    }

    /// Runs a standalone operation block with no script parameters.
    /// Returns `Ok(true)` if the block completed normally, `Ok(false)` if a top-level condition failed.
    pub fn run_ops(&mut self, ops: &[Op]) -> Result<bool, SimError> {
        self.exec_frame(ops, &[], 0)
    }

    /// Calls a registered script by name (`"foo"` or `"script_foo"`) with script parameters.
    pub fn call(&mut self, script: &str, params: &[i64]) -> Result<bool, SimError> {
        let bare = script.strip_prefix("script_").unwrap_or(script);
        let ops = self
            .scripts
            .get(bare)
            .cloned()
            .ok_or_else(|| SimError::UnknownScript(script.to_owned()))?;
        self.exec_frame(&ops, params, 0)
    }
}
