//! Offline Module System operation simulator (ROADMAP B0.7).
//!
//! Executes Module System operation lists without launching Mount & Blade: Warband.
//! Unknown operations return [`SimError::UnsupportedOp`] instead of passing silently.
//! Symbolic names the host never bound are not silent either: every name
//! [`Vm::resolve_name`] had to invent an id for is listed in
//! [`Vm::unbound_names`], so a typo'd troop/party name in an op list is visible
//! after the run instead of quietly becoming a fresh valid id.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt as stdfmt;
use std::rc::Rc;

pub mod fmt_str {
    pub use crate::str_fmt::format_string;
}
#[path = "fmt.rs"]
mod str_fmt;
mod ops;

pub use ops::{op_classes, sim_only_ops, supported_ops};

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
    /// Position-register metadata (sim-internal): slot 0/1 = rotation around
    /// x/y in milli-degrees, slots 2/3/4 = scale x/y/z in milli-meters.
    /// `Pos` itself carries only origin + whole-degree z rotation.
    Position,
}

/// Runtime error raised by the simulator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimError {
    UnsupportedOp(String),
    InvalidRange { op: String, low: i64, high: i64 },
    UnknownScript(String),
    BadArity { op: String, expected: &'static str, got: usize },
    BadTarget { op: String, arg: String },
    DivisionByZero { op: String },
    /// A `val_lshift`/`val_rshift` amount outside `0..64`: the engine's shift
    /// semantics there are not evidenced in the kit, so the sim refuses instead
    /// of masking the amount the way a wrapping shift would.
    InvalidShift { op: String, shift: i64 },
    UnbalancedBlock { op: String, pc: usize },
    StepLimitExceeded(usize),
    CallDepthExceeded(usize),
}

impl stdfmt::Display for SimError {
    fn fmt(&self, f: &mut stdfmt::Formatter<'_>) -> stdfmt::Result {
        match self {
            SimError::UnsupportedOp(op) => write!(f, "unsupported op {op}"),
            SimError::InvalidRange { op, low, high } => write!(f, "op '{op}' needs low < high, got [{low}, {high})"),
            SimError::UnknownScript(s) => write!(f, "unknown script '{s}'"),
            SimError::BadArity { op, expected, got } => {
                write!(f, "op '{op}' expects {expected} args, got {got}")
            }
            SimError::BadTarget { op, arg } => write!(f, "op '{op}' cannot write to {arg}"),
            SimError::DivisionByZero { op } => write!(f, "division by zero in '{op}'"),
            SimError::InvalidShift { op, shift } => write!(f, "op '{op}' shift {shift} is outside 0..64"),
            SimError::UnbalancedBlock { op, pc } => {
                write!(f, "unbalanced block op '{op}' at index {pc}")
            }
            SimError::StepLimitExceeded(limit) => write!(f, "step limit exceeded ({limit})"),
            SimError::CallDepthExceeded(limit) => write!(f, "call depth limit exceeded ({limit})"),
        }
    }
}

impl std::error::Error for SimError {}

/// One party's recorded map-AI dispatch state, as written by the
/// `party_set_ai_*` ops (kit `header_operations.py:683-688`, `:1280-1282`).
///
/// This is a recording of the dispatch calls only: the sim never simulates a
/// party walking toward its target over time. The fields are the literal
/// values the ops were given — `behavior` is an `ai_bhvr_*` number
/// (`ai_bhvr_hold` = 0 … `ai_bhvr_travel_to_point` = 6, `header_parties.py:52-64`;
/// the record default is 0, `kit-meta/records/parties.toml:99-106`), `object`
/// is a party id (0 for "no target", `parties.toml:108-115`), `target_position`
/// is a snapshot of the position register `party_set_ai_target_position` read,
/// `patrol_radius_km` and `initiative` are recorded as written (the kit says
/// initiative is between 0-100; the sim does not clamp or otherwise judge it).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PartyAi {
    pub behavior: i64,
    pub object: i64,
    pub target_position: Pos,
    pub patrol_radius_km: i64,
    pub initiative: i64,
}

/// One recorded party roster stack: a troop type, its healthy+wounded
/// total (`count`, wounded included as in the engine) and how many of
/// them are wounded. The sim records roster edits; it does not simulate
/// recruitment, wages or desertion over time.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PartyStack {
    pub troop: i64,
    pub count: i64,
    pub wounded: i64,
}

/// Host-provided initial state for a [`Vm`]: the troop/quest/agent truth the
/// sim has no record tables for, seeded before any op runs.
///
/// Every entry is an already-resolved integer id (resolve one with
/// [`Vm::resolve_name`] / [`Vm::bind_name`] first); seeding never resolves
/// symbolic names itself. `Seed::default()` seeds nothing, so
/// `Vm::with_seed(Seed::default())` reads exactly like [`Vm::new`] — an
/// unseeded hero, quest, position, faction or relation reads neutrally
/// (false / 0 / the zero position).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seed {
    /// Troops `troop_is_hero` reads as heroes.
    pub hero_troops: BTreeSet<i64>,
    /// Quests `check_quest_active` reads as active.
    pub quest_active: BTreeSet<i64>,
    /// Quests `check_quest_succeeded` reads as succeeded.
    pub quest_succeeded: BTreeSet<i64>,
    /// Quests `check_quest_failed` reads as failed.
    pub quest_failed: BTreeSet<i64>,
    /// Quests `check_quest_concluded` reads as concluded.
    pub quest_concluded: BTreeSet<i64>,
    /// Progression value `set_quest_progression` last wrote per quest.
    pub quest_progression: BTreeMap<i64, i64>,
    /// Position `party_get_position` hands over per party, in [`Pos`] micrometers.
    pub party_positions: BTreeMap<i64, Pos>,
    /// Recorded map-AI state `get_party_ai_*` / `party_get_ai_target_position` read per party.
    pub party_ai: BTreeMap<i64, PartyAi>,
    /// Position `agent_get_position` hands over per agent, in [`Pos`] micrometers.
    pub agent_positions: BTreeMap<i64, Pos>,
    /// Faction `store_troop_faction` / `store_faction_of_troop` reads per troop.
    pub troop_factions: BTreeMap<i64, i64>,
    /// Level `store_character_level` reads per troop; an unseeded troop reads 0.
    pub troop_levels: BTreeMap<i64, i64>,
    /// Gold purse `player_get_gold` / `store_troop_gold` read per troop; an
    /// unseeded troop reads 0.
    pub troop_gold: BTreeMap<i64, i64>,
    /// Display names `str_store_item_name` reads per item; an unseeded item
    /// reads empty, like `troop_names`.
    pub item_names: BTreeMap<i64, String>,
    /// Plural display names (`str_store_item_name_plural` / `_by_count`).
    pub item_name_plurals: BTreeMap<i64, String>,
    /// Plural troop names (`str_store_troop_name_plural` / `_by_count`).
    pub troop_name_plurals: BTreeMap<i64, String>,
    /// Quest names `str_store_quest_name` reads per quest.
    pub quest_names: BTreeMap<i64, String>,
    /// Info-page names `str_store_info_page_name` reads per info page.
    pub info_page_names: BTreeMap<i64, String>,
    /// Character class names `str_store_class_name` reads per class id.
    pub class_names: BTreeMap<i64, String>,
    /// Starting positions of scene-prop instances, keyed by
    /// `(scene_prop_kind, instance_no)` (`scene_prop_get_instance`
    /// handles are minted for these at apply time, in key order).
    pub prop_instance_positions: BTreeMap<(i64, i64), Pos>,
    /// Value `store_relation` reads per ordered faction pair.
    pub relations: BTreeMap<(i64, i64), i64>,
    /// Member stacks `party_add_members` and the count/stack getters read per party.
    pub party_member_stacks: BTreeMap<i64, Vec<PartyStack>>,
    /// Prisoner stacks `party_add_prisoners` and the prisoner getters read per party.
    pub party_prisoner_stacks: BTreeMap<i64, Vec<PartyStack>>,
    /// Leader troop per party, as `party_add_leader` recorded it.
    pub party_leaders: BTreeMap<i64, i64>,
    /// Seed for the deterministic random stream (`store_random*`); `None`
    /// keeps the fixed default stream, so an unseeded `Vm` is reproducible.
    pub rng_seed: Option<i64>,
}

impl Seed {
    /// An empty seed: applying it changes nothing.
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks `troop` as a hero.
    pub fn hero_troop(mut self, troop: i64) -> Self {
        self.hero_troops.insert(troop);
        self
    }

    /// Marks `quest` active.
    pub fn active_quest(mut self, quest: i64) -> Self {
        self.quest_active.insert(quest);
        self
    }

    /// Marks `quest` succeeded.
    pub fn succeeded_quest(mut self, quest: i64) -> Self {
        self.quest_succeeded.insert(quest);
        self
    }

    /// Marks `quest` failed.
    pub fn failed_quest(mut self, quest: i64) -> Self {
        self.quest_failed.insert(quest);
        self
    }

    /// Marks `quest` concluded.
    pub fn concluded_quest(mut self, quest: i64) -> Self {
        self.quest_concluded.insert(quest);
        self
    }

    /// Records the progression value `set_quest_progression` wrote for `quest`.
    pub fn quest_progression(mut self, quest: i64, value: i64) -> Self {
        self.quest_progression.insert(quest, value);
        self
    }

    /// Places `party` at `pos` (exact micrometers, as [`Pos`] stores it).
    pub fn party_position(mut self, party: i64, pos: Pos) -> Self {
        self.party_positions.insert(party, pos);
        self
    }

    /// Records the map-AI state of `party`, as the `party_set_ai_*` ops write it.
    pub fn party_ai(mut self, party: i64, ai: PartyAi) -> Self {
        self.party_ai.insert(party, ai);
        self
    }

    /// Places `agent` at `pos` (exact micrometers, as [`Pos`] stores it).
    pub fn agent_position(mut self, agent: i64, pos: Pos) -> Self {
        self.agent_positions.insert(agent, pos);
        self
    }

    /// Gives `troop` faction `faction`.
    pub fn troop_faction(mut self, troop: i64, faction: i64) -> Self {
        self.troop_factions.insert(troop, faction);
        self
    }

    /// Seeds the level `store_character_level` reads for `troop`.
    pub fn troop_level(mut self, troop: i64, level: i64) -> Self {
        self.troop_levels.insert(troop, level);
        self
    }

    /// Seeds the gold purse `player_get_gold` / `store_troop_gold` read for `troop`.
    pub fn troop_gold(mut self, troop: i64, amount: i64) -> Self {
        self.troop_gold.insert(troop, amount);
        self
    }

    /// Seeds the display name `str_store_item_name` reads for `item`.
    pub fn item_name(mut self, item: i64, text: impl Into<String>) -> Self {
        self.item_names.insert(item, text.into());
        self
    }

    /// Seeds the plural display name read by the `_plural`/`_by_count` item stores.
    pub fn item_name_plural(mut self, item: i64, text: impl Into<String>) -> Self {
        self.item_name_plurals.insert(item, text.into());
        self
    }

    /// Seeds the plural troop name read by the `_plural`/`_by_count` troop stores.
    pub fn troop_name_plural(mut self, troop: i64, text: impl Into<String>) -> Self {
        self.troop_name_plurals.insert(troop, text.into());
        self
    }

    /// Seeds the name `str_store_quest_name` reads for `quest`.
    pub fn quest_name(mut self, quest: i64, text: impl Into<String>) -> Self {
        self.quest_names.insert(quest, text.into());
        self
    }

    /// Seeds the name `str_store_info_page_name` reads for the info page.
    pub fn info_page_name(mut self, page: i64, text: impl Into<String>) -> Self {
        self.info_page_names.insert(page, text.into());
        self
    }

    /// Seeds the name `str_store_class_name` reads for the class id.
    pub fn class_name(mut self, class: i64, text: impl Into<String>) -> Self {
        self.class_names.insert(class, text.into());
        self
    }

    /// Seeds the starting position of scene-prop instance `instance_no`
    /// of kind `kind` (exact micrometers, as [`Pos`] stores them).
    pub fn prop_instance_position(mut self, kind: i64, instance_no: i64, pos: Pos) -> Self {
        self.prop_instance_positions.insert((kind, instance_no), pos);
        self
    }

    /// Records the relation of the ordered pair `(faction_1, faction_2)`, as `set_relation` writes it.
    pub fn relation(mut self, faction_1: i64, faction_2: i64, value: i64) -> Self {
        self.relations.insert((faction_1, faction_2), value);
        self
    }

    /// Seeds the member roster stacks of `party` (in stack order).
    pub fn party_members(mut self, party: i64, stacks: Vec<PartyStack>) -> Self {
        self.party_member_stacks.insert(party, stacks);
        self
    }

    /// Seeds the prisoner roster stacks of `party` (in stack order).
    pub fn party_prisoners(mut self, party: i64, stacks: Vec<PartyStack>) -> Self {
        self.party_prisoner_stacks.insert(party, stacks);
        self
    }

    /// Seeds the leader troop of `party`, as `party_add_leader` records it.
    pub fn party_leader(mut self, party: i64, troop: i64) -> Self {
        self.party_leaders.insert(party, troop);
        self
    }

    /// Seeds the deterministic random stream (see `Vm::next_rand_u64`).
    pub fn rng_seed(mut self, seed: i64) -> Self {
        self.rng_seed = Some(seed);
        self
    }
}

/// One presentation overlay as the `create_*_overlay` ops mint it and the
/// `overlay_set_*` ops mutate it: recorded dispatch state only (the sim
/// never renders), snapshotting string-register text and position
/// registers at call time, like the mission-camera recording. Overlay ids
/// are sim-assigned (1, 2, … in creation order); the engine's own handle
/// values are opaque to scripts, which only pass them back.
#[derive(Debug, Clone, PartialEq)]
pub struct Overlay {
    /// Creation kind (`text`, `mesh`, `slider`, … — the op name between
    /// `create_` and `_overlay`).
    pub kind: String,
    /// Text snapshot for text-bearing kinds (`create_text_overlay` and
    /// `overlay_set_text` read the string register at call time).
    pub text: String,
    /// Primary mesh/item/tableau id argument (0 when the kind has none).
    pub mesh: i64,
    /// Second mesh or tableau-material id (image-button / tableau kinds).
    pub mesh2: i64,
    /// Value argument (slider/progress bounds live in `value`/`value2`;
    /// `overlay_set_val` writes `value`).
    pub value: i64,
    pub value2: i64,
    /// Optional trailing creation flags argument (e.g. the `tf_*` word
    /// `create_text_overlay` takes in Native presentations).
    pub flags: i64,
    pub color: i64,
    pub alpha: i64,
    pub hilight_color: i64,
    pub hilight_alpha: i64,
    /// Position/size snapshots (`overlay_set_position`/`_size` copy the
    /// register; only x/y are used by the engine, the whole `Pos` is kept).
    pub position: Pos,
    pub size: Pos,
    pub area_size: Pos,
    pub mesh_rotation: Pos,
    pub boundaries: (i64, i64),
    /// `overlay_set_display` state; created overlays start shown.
    pub display: bool,
    pub tooltip: String,
    /// Container overlay id this overlay attaches to (-1 = none, the
    /// `overlay_set_container_overlay` reset value).
    pub container: i64,
    pub additional_render_height: i64,
    /// Material name snapshot (`overlay_set_material` reads a string register).
    pub material: String,
    /// Combo-box items added by `overlay_add_item`, in order.
    pub items: Vec<String>,
    pub focus: bool,
    /// Last `overlay_animate_to_*` call recorded as
    /// `(what, duration_ms, target_a, target_b)`: for position/size
    /// animations a/b are the snapshot's x/y micrometers, for
    /// color/alpha animations a is the target value and b is 0. Nothing
    /// animates over time here — the recording is the observable state,
    /// like `mission_cam_animate_*`.
    pub animate: Option<(String, i64, i64, i64)>,
}

impl Default for Overlay {
    fn default() -> Self {
        Self {
            kind: String::new(),
            text: String::new(),
            mesh: 0,
            mesh2: 0,
            value: 0,
            value2: 0,
            flags: 0,
            color: 0,
            alpha: 0,
            hilight_color: 0,
            hilight_alpha: 0,
            position: Pos::default(),
            size: Pos::default(),
            area_size: Pos::default(),
            mesh_rotation: Pos::default(),
            boundaries: (0, 0),
            display: false,
            tooltip: String::new(),
            container: 0,
            additional_render_height: 0,
            material: String::new(),
            items: Vec::new(),
            focus: false,
            animate: None,
        }
    }
}

/// One recorded `cur_tableau_*` dispatch (see [`Vm::tableau_calls`]):
/// numeric arguments resolved at call time, position-register arguments
/// snapshotted into `position`/`position2` (the second only for the
/// mesh-with-scale variant, whose scale is a position register too).
#[derive(Debug, Clone, PartialEq)]
pub struct TableauCall {
    pub op: String,
    pub args: Vec<i64>,
    pub position: Option<Pos>,
    pub position2: Option<Pos>,
}

/// One scene-prop instance as the `scene_prop_*` / `prop_instance_*` ops
/// address it: recorded state only (positions are snapshots, animation
/// and dynamics are recorded dispatches — nothing is simulated over
/// time, matching the party-AI recording discipline).
#[derive(Debug, Clone, PartialEq)]
pub struct PropInstance {
    /// Scene-prop kind id this instance belongs to.
    pub kind: i64,
    /// Instance number within the kind (the `scene_prop_get_instance` key).
    pub instance_no: i64,
    pub position: Pos,
    pub starting_position: Pos,
    /// Scale triple as last written by `prop_instance_set_scale`
    /// (fixed-point values, carried verbatim; (0,0,0) until set).
    pub scale: (i64, i64, i64),
    pub variation_id: i64,
    pub variation_id_2: i64,
    pub visible: bool,
    /// Max hit points (`scene_prop_set_hit_points` writes max and current
    /// together, as Native init triggers set the pool once).
    pub hit_points: i64,
    pub cur_hit_points: i64,
    pub team: i64,
    pub prune_time: i64,
    /// Last fade call: `(fading_out, time)`.
    pub fade: Option<(bool, i64)>,
    pub animating: bool,
    pub animation_target: Pos,
    pub animation_duration: i64,
    pub rotate_angle: i64,
    pub rotation_initialized: bool,
    pub physics_enabled: bool,
    /// Dynamics values as last set (recorded, never integrated).
    pub dyn_mass_friction: i64,
    pub dyn_velocity: i64,
    pub dyn_omega: i64,
    pub dyn_impulse: i64,
    /// Sound id last played (`prop_instance_play_sound`), 0 when stopped.
    pub sound: i64,
    /// Particle system ids added and not yet stopped, in add order.
    pub particle_systems: Vec<i64>,
    pub attached_missiles: i64,
}

impl Default for PropInstance {
    fn default() -> Self {
        Self {
            kind: 0,
            instance_no: 0,
            position: Pos::default(),
            starting_position: Pos::default(),
            scale: (0, 0, 0),
            variation_id: 0,
            variation_id_2: 0,
            visible: true,
            hit_points: 0,
            cur_hit_points: 0,
            team: 0,
            prune_time: 0,
            fade: None,
            animating: false,
            animation_target: Pos::default(),
            animation_duration: 0,
            rotate_angle: 0,
            rotation_initialized: false,
            physics_enabled: false,
            dyn_mass_friction: 0,
            dyn_velocity: 0,
            dyn_omega: 0,
            dyn_impulse: 0,
            sound: 0,
            particle_systems: Vec::new(),
            attached_missiles: 0,
        }
    }
}

/// Warband Module System virtual machine.
#[derive(Debug, Clone)]
pub struct Vm {
    /// Registered scripts by bare name. The op list sits behind an `Rc` so a
    /// `call_script` clones a pointer, not the whole op list, on every call
    /// (the clone used to be the full `Vec<Op>`); the frame borrows through it
    /// while the `Vm` stays mutably borrowed for the callee's own state.
    pub scripts: BTreeMap<String, Rc<Vec<Op>>>,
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
    pub faction_names: BTreeMap<i64, String>,
    /// Host-seeded display names for the `str_store_*_name` family
    /// (items, quests, info pages, classes, plurals); an unseeded id reads
    /// empty, like `troop_names`.
    pub item_names: BTreeMap<i64, String>,
    pub item_name_plurals: BTreeMap<i64, String>,
    pub troop_name_plurals: BTreeMap<i64, String>,
    pub quest_names: BTreeMap<i64, String>,
    pub info_page_names: BTreeMap<i64, String>,
    pub class_names: BTreeMap<i64, String>,
    /// Pairwise faction relations as written by `set_relation`, keyed by the
    /// ordered pair it was given. The sim records the pair literally; whether
    /// the engine also mirrors a write into the reverse pair is not evidenced
    /// in the repo docs/kit-meta, so a reverse read reads 0 here (see the
    /// W7-15 report) rather than the mirrored value.
    pub relations: BTreeMap<(i64, i64), i64>,
    /// Each troop's faction as written by `troop_set_faction`; an unseen troop
    /// reads 0, like an unseen slot.
    pub troop_factions: BTreeMap<i64, i64>,
    /// Each troop's level as seeded (`store_character_level`); an unseen troop
    /// reads 0, like an unseen slot.
    pub troop_levels: BTreeMap<i64, i64>,
    /// Each troop's gold purse as seeded / written by the gold ops
    /// (`player_set_gold`, `troop_add_gold`, `troop_remove_gold`); an unseen
    /// troop reads 0, like an unseen slot.
    pub troop_gold: BTreeMap<i64, i64>,
    /// Troops the host marks as heroes (`troop_is_hero`); the sim has no troop
    /// record table, so an unmarked troop is not a hero here.
    pub hero_troops: BTreeSet<i64>,
    /// Quests the host marks active / succeeded (`check_quest_active` /
    /// `check_quest_succeeded`); an unmarked quest reads as neither.
    pub quest_active: BTreeSet<i64>,
    pub quest_succeeded: BTreeSet<i64>,
    /// Quests the host marks failed (`check_quest_failed`), like the active /
    /// succeeded sets above; an unmarked quest reads as not failed.
    pub quest_failed: BTreeSet<i64>,
    /// Quests the host marks concluded (`check_quest_concluded`); an unmarked
    /// quest reads as not concluded. `succeed_quest` / `fail_quest` also
    /// conclude (`header_operations.py:551-552`, "#also concludes the quest").
    pub quest_concluded: BTreeSet<i64>,
    /// Progression per quest as written by `set_quest_progression`; an unseen
    /// quest reads 0. There is no getter op for it in the kit, so this map is
    /// the only reading of a write.
    pub quest_progression: BTreeMap<i64, i64>,
    /// Host-seeded (or `party_set_position`-written) position of each party,
    /// handed to a position register by `party_get_position`; an unseen party
    /// hands over the zero position, like `agent_positions`.
    pub party_positions: BTreeMap<i64, Pos>,
    /// Each party's recorded map-AI dispatch state (see [`PartyAi`]); an
    /// unseen party reads the default (hold, no target, zero position).
    pub party_ai: BTreeMap<i64, PartyAi>,
    /// Host-seeded position of each agent, handed to a position register by
    /// `agent_get_position`; an unseen agent hands over the zero position.
    pub agent_positions: BTreeMap<i64, Pos>,
    /// Items each troop carries, in `troop_add_item` order: `(item_id, modifier)`.
    pub troop_items: BTreeMap<i64, Vec<(i64, i64)>>,
    /// Recorded member roster stacks per party (see [`PartyStack`]), in
    /// stack order; an unseen party reads as an empty roster.
    pub party_member_stacks: BTreeMap<i64, Vec<PartyStack>>,
    /// Recorded prisoner roster stacks per party (see [`PartyStack`]).
    pub party_prisoner_stacks: BTreeMap<i64, Vec<PartyStack>>,
    /// Recorded leader troop per party (`party_add_leader`); the kit has
    /// no getter op for it, so this is observable state only.
    pub party_leaders: BTreeMap<i64, i64>,
    /// Deterministic RNG stream state (see `next_rand_u64`);
    /// seeded via [`Seed`], never from the system clock.
    pub rng_state: u64,
    pub named_ids: BTreeMap<String, i64>,
    /// Names [`Vm::resolve_name`] invented an id for, in first-seen order: the
    /// host never [`bind_name`](Vm::bind_name)d them (built-ins `trp_player` /
    /// `p_main_party` and numeric names never land here). A typo'd name in an
    /// op list therefore shows up here after the run instead of passing
    /// silently as a fresh valid id; `bind_name` removes a name again.
    pub unbound_names: Vec<String>,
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
    /// `display_log_message` lines `(text, colour)`, kept apart from the
    /// on-screen `messages` above: the log window is a different channel.
    pub log_messages: Vec<(String, i64)>,
    /// The scene/visitor/mission state the farewell village option sets up
    /// (`set_jump_mission`, `jump_to_scene`, `modify_visitors_at_site`,
    /// `set_visitor`, `change_screen_mission`), recorded like `current_menu`.
    pub mission_screen: bool,
    pub jump_mission_template: Option<i64>,
    pub current_scene: Option<i64>,
    pub scene_entry: i64,
    pub modified_visitor_scene: Option<i64>,
    /// Visitor seated per scene entry: entry number -> `(troop_id, dna)`.
    pub visitors: BTreeMap<i64, (i64, String)>,
    /// The presentation `start_presentation` opened and the duration
    /// `presentation_set_duration` last gave it (0 until the first call).
    pub current_presentation: Option<i64>,
    pub presentation_duration: i64,
    /// The last `mission_cam_set_mode` call (mode, duration ms, value) and
    /// `mission_cam_animate_to_position` call (position snapshot, its register
    /// number, duration ms, value), recorded like the menu tableau above.
    pub mission_cam_mode: i64,
    pub mission_cam_mode_duration: i64,
    pub mission_cam_mode_value: i64,
    pub mission_cam_target_position: Pos,
    pub mission_cam_target_register: i64,
    pub mission_cam_animate_duration: i64,
    pub mission_cam_animate_value: i64,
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
    /// Presentation overlays by sim-assigned id (see [`Overlay`]).
    pub overlays: BTreeMap<i64, Overlay>,
    /// Next overlay id `create_*_overlay` hands out (starts at 1).
    pub next_overlay_id: i64,
    /// The container `set_container_overlay` last named (-1 = reset/none).
    pub container_overlay: i64,
    /// `show_object_details_overlay` state (0 = hide, 1 = show).
    pub object_details_visible: bool,
    /// Tableau-cursor dispatch recording (`cur_tableau_*` ops), in call
    /// order: the tableau an init trigger fills is engine-rendered, so the
    /// sim records the draw calls rather than pixels — the same recorded
    /// dispatch discipline as the mission camera.
    pub tableau_calls: Vec<TableauCall>,
    /// `cur_tableau_set_background_color` / `_set_ambient_light` /
    /// `_set_camera_position` / `_set_camera_parameters` state.
    pub tableau_background_color: i64,
    pub tableau_ambient_light: (i64, i64, i64),
    pub tableau_camera_position: Pos,
    pub tableau_camera_parameters: (i64, i64, i64, i64, i64),
    pub tableau_alpha_mask: bool,
    /// `cur_tableau_set_override_flags` value and the override items added
    /// by `cur_tableau_add_override_item` (cleared by `_clear_override_items`).
    pub tableau_override_flags: i64,
    pub tableau_override_items: Vec<i64>,
    /// `cur_item/scene_prop/map_icon_set_tableau_material` and
    /// `cur_agent_set_banner_tableau_material` records:
    /// `(owner kind, tableau_material_id, instance_code)`.
    pub tableau_materials_set: Vec<(String, i64, i64)>,
    /// `add_*_note_tableau_mesh` attachments, keyed by
    /// `(owner kind, owner id)` -> tableau material id.
    pub note_tableau_meshes: BTreeMap<(String, i64), i64>,
    /// Scene-prop instances by sim-assigned handle (see [`PropInstance`]);
    /// handles mint sequentially from 1 via `scene_prop_get_instance`.
    pub prop_instances: BTreeMap<i64, PropInstance>,
    /// `(scene_prop_kind, instance_no)` -> handle lookup.
    pub prop_instance_handles: BTreeMap<(i64, i64), i64>,
    /// Next prop-instance handle to mint (starts at 1).
    pub next_prop_instance_id: i64,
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
            faction_names: BTreeMap::new(),
            item_names: BTreeMap::new(),
            item_name_plurals: BTreeMap::new(),
            troop_name_plurals: BTreeMap::new(),
            quest_names: BTreeMap::new(),
            info_page_names: BTreeMap::new(),
            class_names: BTreeMap::new(),
            relations: BTreeMap::new(),
            troop_factions: BTreeMap::new(),
            troop_levels: BTreeMap::new(),
            troop_gold: BTreeMap::new(),
            hero_troops: BTreeSet::new(),
            quest_active: BTreeSet::new(),
            quest_succeeded: BTreeSet::new(),
            quest_failed: BTreeSet::new(),
            quest_concluded: BTreeSet::new(),
            quest_progression: BTreeMap::new(),
            party_positions: BTreeMap::new(),
            party_ai: BTreeMap::new(),
            agent_positions: BTreeMap::new(),
            troop_items: BTreeMap::new(),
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
            log_messages: Vec::new(),
            mission_screen: false,
            jump_mission_template: None,
            current_scene: None,
            scene_entry: 0,
            modified_visitor_scene: None,
            visitors: BTreeMap::new(),
            current_presentation: None,
            presentation_duration: 0,
            mission_cam_mode: 0,
            mission_cam_mode_duration: 0,
            mission_cam_mode_value: 0,
            mission_cam_target_position: Pos::default(),
            mission_cam_target_register: 0,
            mission_cam_animate_duration: 0,
            mission_cam_animate_value: 0,
            current_menu: None,
            screen_returned: false,
            menu_tableau_material: 0,
            menu_tableau_value: 0,
            menu_tableau_position: Pos::default(),
            menu_tableau_position_register: 0,
            overlays: BTreeMap::new(),
            next_overlay_id: 1,
            container_overlay: -1,
            object_details_visible: false,
            tableau_calls: Vec::new(),
            tableau_background_color: 0,
            tableau_ambient_light: (0, 0, 0),
            tableau_camera_position: Pos::default(),
            tableau_camera_parameters: (0, 0, 0, 0, 0),
            tableau_alpha_mask: false,
            tableau_override_flags: 0,
            tableau_override_items: Vec::new(),
            tableau_materials_set: Vec::new(),
            note_tableau_meshes: BTreeMap::new(),
            prop_instances: BTreeMap::new(),
            prop_instance_handles: BTreeMap::new(),
            next_prop_instance_id: 1,
            step_limit: 200_000,
            call_depth_limit: 64,
            steps: 0,
            party_member_stacks: BTreeMap::new(),
            party_prisoner_stacks: BTreeMap::new(),
            party_leaders: BTreeMap::new(),
            rng_state: 0x2545_F491_4F6C_DD1D,
            unbound_names: Vec::new(),
        }
    }

    /// A fresh [`Vm::new`] with `seed` applied; see [`Seed`]. Ids in the seed
    /// must already be resolved — a caller seeding symbolic names resolves
    /// them on its own `Vm` and uses [`Vm::apply_seed`] instead.
    pub fn with_seed(seed: Seed) -> Self {
        let mut vm = Self::new();
        vm.apply_seed(seed);
        vm
    }

    /// Seeds host truth into this `Vm`: set entries are unioned in, map
    /// entries overwrite any existing value for their key. Applying
    /// [`Seed::default`] changes nothing.
    pub fn apply_seed(&mut self, seed: Seed) {
        self.hero_troops.extend(seed.hero_troops);
        self.quest_active.extend(seed.quest_active);
        self.quest_succeeded.extend(seed.quest_succeeded);
        self.quest_failed.extend(seed.quest_failed);
        self.quest_concluded.extend(seed.quest_concluded);
        self.quest_progression.extend(seed.quest_progression);
        self.party_positions.extend(seed.party_positions);
        self.party_ai.extend(seed.party_ai);
        self.agent_positions.extend(seed.agent_positions);
        self.troop_factions.extend(seed.troop_factions);
        self.troop_levels.extend(seed.troop_levels);
        self.troop_gold.extend(seed.troop_gold);
        self.item_names.extend(seed.item_names);
        self.item_name_plurals.extend(seed.item_name_plurals);
        self.troop_name_plurals.extend(seed.troop_name_plurals);
        self.quest_names.extend(seed.quest_names);
        self.info_page_names.extend(seed.info_page_names);
        self.class_names.extend(seed.class_names);
        for ((kind, instance_no), pos) in seed.prop_instance_positions {
            let handle = self.next_prop_instance_id;
            self.next_prop_instance_id = self.next_prop_instance_id.wrapping_add(1);
            self.prop_instance_handles.insert((kind, instance_no), handle);
            self.prop_instances.insert(
                handle,
                PropInstance { kind, instance_no, position: pos, starting_position: pos, ..Default::default() },
            );
        }
        self.relations.extend(seed.relations);
        self.party_member_stacks.extend(seed.party_member_stacks);
        self.party_prisoner_stacks.extend(seed.party_prisoner_stacks);
        self.party_leaders.extend(seed.party_leaders);
        if let Some(seed) = seed.rng_seed {
            self.rng_state = (seed as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
        }
    }

    /// Next deterministic random output (Knuth MMIX LCG, high bits): the
    /// sim's answer to the engine's unseeded stream — same seed, same
    /// sequence, every run. Engine-stream parity is NOT claimed.
    pub(crate) fn next_rand_u64(&mut self) -> u64 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.rng_state >> 11
    }

    /// Registers a script by bare name (e.g. `"uw_a_f"`); calling `"script_uw_a_f"` resolves it too.
    pub fn add_script(&mut self, name: impl Into<String>, ops: Vec<Op>) {
        let name = name.into();
        let bare = name.strip_prefix("script_").unwrap_or(&name).to_owned();
        self.scripts.insert(bare, Rc::new(ops));
    }

    /// Binds a symbolic kit name (`"trp_player"`, `"slot_foo"`) to a specific integer ID.
    /// Binding a name that [`Vm::resolve_name`] had auto-assigned removes it from
    /// [`Vm::unbound_names`] again.
    pub fn bind_name(&mut self, name: impl Into<String>, id: i64) {
        let name = name.into();
        self.unbound_names.retain(|unbound| unbound != &name);
        self.named_ids.insert(name, id);
    }

    /// Resolves a symbolic name to its integer ID, assigning a deterministic ID if unseen.
    /// An invented id is recorded in [`Vm::unbound_names`] (first-seen order) so the
    /// invention is visible to the host after the run; the id assignment itself is
    /// unchanged (deterministic from 1000, stable across calls).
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
        self.unbound_names.push(name.to_owned());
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

    /// Reads the relation recorded for the ordered faction pair, defaulting to 0.
    pub fn relation(&self, faction_1: i64, faction_2: i64) -> i64 {
        self.relations.get(&(faction_1, faction_2)).copied().unwrap_or(0)
    }

    /// Records a faction relation for the ordered pair, as `set_relation` writes it.
    pub fn set_relation(&mut self, faction_1: i64, faction_2: i64, value: i64) {
        self.relations.insert((faction_1, faction_2), value);
    }

    /// Reads a troop's recorded faction, defaulting to 0.
    pub fn troop_faction(&self, troop: i64) -> i64 {
        self.troop_factions.get(&troop).copied().unwrap_or(0)
    }

    /// Sets a troop's faction, as `troop_set_faction` writes it.
    pub fn set_troop_faction(&mut self, troop: i64, faction: i64) {
        self.troop_factions.insert(troop, faction);
    }

    /// Reads a party's recorded map-AI state, defaulting to [`PartyAi::default`]
    /// (hold, no target) for a party no `party_set_ai_*` op has touched.
    pub fn party_ai_state(&self, party: i64) -> PartyAi {
        self.party_ai.get(&party).copied().unwrap_or_default()
    }

    /// Records one party's map-AI state, as a `party_set_ai_*` op writes it.
    pub fn set_party_ai(&mut self, party: i64, ai: PartyAi) {
        self.party_ai.insert(party, ai);
    }

    /// Reads a party's recorded position, defaulting to the zero position.
    pub fn party_position(&self, party: i64) -> Pos {
        self.party_positions.get(&party).copied().unwrap_or_default()
    }

    /// Records a party's position, as `party_set_position` writes it (a snapshot;
    /// later writes to the source position register do not move the party here).
    pub fn set_party_position(&mut self, party: i64, pos: Pos) {
        self.party_positions.insert(party, pos);
    }

    /// Reads a quest's recorded progression, defaulting to 0.
    pub fn quest_progression_value(&self, quest: i64) -> i64 {
        self.quest_progression.get(&quest).copied().unwrap_or(0)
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
