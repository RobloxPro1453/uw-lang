//! Offline Module System operation simulator (ROADMAP B0.7).
//!
//! Executes Module System operation lists without launching Mount & Blade: Warband.
//! Unknown operations return [`SimError::UnsupportedOp`] instead of passing silently.
//! Symbolic names the host never bound are not silent either: every name
//! [`Vm::resolve_name`] had to invent an id for is listed in
//! [`Vm::unbound_names`], so a typo'd troop/party name in an op list is visible
//! after the run instead of quietly becoming a fresh valid id.
//!
//! Saved flow copies: [`Vm::save_flows`] snapshots the globals, campaign clock
//! and flow lock specs; [`Vm::load_flows`] restores them and cancels saved
//! copies whose `flows.lock` shape generation changed (a body-only edit keeps
//! its generation and the copies continue).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt as stdfmt;
use std::sync::Arc;

use shared::Shared;

pub mod fmt_str {
    pub use crate::str_fmt::format_string;
}
#[path = "fmt.rs"]
mod str_fmt;
pub mod bridge;
pub mod dialog;
pub mod fidelity;
pub mod host;
pub mod shared;
pub mod watch;
mod globals;
mod known;
mod load;
mod ops;
mod ready;
mod slots;
pub mod ui;

pub use bridge::{
    PresentationInfo, PresentationLoadError, PresentationRecord, PRESENTATION_OTHER_TRIGGERS,
    PRESENTATION_PREFIX,
};
pub use dialog::{
    DialogEdit, DialogEditChange, DialogEnd, DialogError, DialogLine, DialogLineKind,
    DialogLineRecord, DialogMachine, DialogOption, DialogPhase, DialogTable, DialogUtterance,
    CLOSE_WINDOW, DEFAULT_DIALOG_STEP_LIMIT, DEFAULT_INITIAL_STATE,
};
pub use load::{
    CancelReason, CancelledCopy, ContinuedCopy, FlowSave, FlowSpec, LoadReport,
};
pub use globals::Globals;
pub use slots::Slots;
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
    PartyTemplate,
    Agent,
    Faction,
    Item,
    Scene,
    /// Quest slots (`quest_*_slot`, `header_operations.py:245-288`); entity is a quest id.
    Quest,
    /// Scene-prop instance slots (`scene_prop_*_slot`, `header_operations.py:249-288`);
    /// entity is a `scene_prop_get_instance` handle.
    SceneProp,
    /// Player slots (`player_*_slot`, `header_operations.py:247-286`).
    Player,
    /// Team slots (`team_*_slot`, `header_operations.py:248-287`).
    Team,
    /// Position-register metadata (sim-internal): slot 0/1 = rotation around
    /// x/y in milli-degrees, slots 2/3/4 = scale x/y/z in milli-meters.
    /// `Pos` itself carries only origin + whole-degree z rotation.
    Position,
}

/// `sf_no_horses` scene flag (`header_scenes.py:18`): "Horses are not avaible".
/// `scene_allows_mounted_units` reads its inverse from the current scene's flags.
pub const SF_NO_HORSES: i64 = 0x0000_0800;

/// Recorded animated extra map icon of a party (`party_set_extra_icon`,
/// `header_operations.py:736`). Values are stored exactly as written; the
/// frequencies are documented by the kit as revolutions per second and the
/// distance unit is not given (the op's meaning is low-confidence, `~`, so
/// this is recorded dispatch state only, never animated).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PartyExtraIcon {
    pub map_icon_id: i64,
    pub up_down_distance_fp: i64,
    pub up_down_frequency_fp: i64,
    pub rotate_frequency_fp: i64,
    pub fade_in_out_frequency_fp: i64,
}

/// Recorded campaign state of one party for the V02 `party_*` property ops.
///
/// Every field is a plain recording of the literal values the ops were given
/// (or host truth from [`Seed`]); nothing is derived over time. Defaults:
/// scalars 0, `extra_icon` `None`, empty strings/maps/vectors, `cur_town` and
/// `battle_opponent` -1 (the "no party" sentinel Native checks with `lt < 0`
/// after `party_get_attached_to` / `party_get_battle_opponent`), `helpfulness`
/// 100 (the kit comment states "100 default", `header_operations.py:692`),
/// and `note_available` false. `battle_side` is the literal side recorded by
/// `party_quick_attach_to_current_battle` (0 player side, 1 enemy side).
/// `ignore_player_until_hours` is `current_hours + duration_in_hours` as a
/// convenience timestamp (the op has no getter; a guess).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartyState {
    pub template_id: i64,
    pub faction: i64,
    pub flags: i64,
    pub marshall: i64,
    pub icon: i64,
    pub extra_icon: Option<PartyExtraIcon>,
    pub extra_text: String,
    pub aggressiveness: i64,
    pub courage: i64,
    pub bandit_attraction: i64,
    pub helpfulness: i64,
    pub ignore_with_player_party: i64,
    pub ignore_player_until_hours: i64,
    pub next_battle_simulation_time: i64,
    pub morale: i64,
    pub note_available: bool,
    pub cur_town: i64,
    pub current_terrain: i64,
    pub battle_opponent: i64,
    pub battle_side: Option<i64>,
    pub companion_capacity: i64,
    pub prisoner_capacity: i64,
    pub skills: BTreeMap<i64, i64>,
    pub xp: i64,
    pub stack_xp: BTreeMap<i64, i64>,
    pub particle_systems: Vec<i64>,
}

impl Default for PartyState {
    fn default() -> Self {
        Self {
            template_id: 0,
            faction: 0,
            flags: 0,
            marshall: 0,
            icon: 0,
            extra_icon: None,
            extra_text: String::new(),
            aggressiveness: 0,
            courage: 0,
            bandit_attraction: 0,
            helpfulness: 100,
            ignore_with_player_party: 0,
            ignore_player_until_hours: 0,
            next_battle_simulation_time: 0,
            morale: 0,
            note_available: false,
            cur_town: -1,
            current_terrain: 0,
            battle_opponent: -1,
            battle_side: None,
            companion_capacity: 0,
            prisoner_capacity: 0,
            skills: BTreeMap::new(),
            xp: 0,
            stack_xp: BTreeMap::new(),
            particle_systems: Vec::new(),
        }
    }
}

/// Equipment slots of a troop inventory: `num_equipment_kinds = ek_food + 1`
/// (slots 0..=9: `ek_item_0`..`ek_item_3`, `ek_head`, `ek_body`, `ek_foot`,
/// `ek_gloves`, `ek_horse`, `ek_food`; `header_items.py:110-120,124`).
pub const TROOP_EQUIPMENT_SLOTS: i64 = 10;

/// Backpack slots of a troop inventory (`max_inventory_items`,
/// `header_items.py:123`; Native iterates
/// `num_equipment_kinds .. max_inventory_items + num_equipment_kinds`,
/// `module_game_menus.py:7691`).
pub const TROOP_MAX_INVENTORY_ITEMS: i64 = 96;

/// Default inventory capacity in slots: equipment (10) + backpack (96) = 106.
/// The kit gives the two array sizes; whether the engine reports the same
/// capacity for every troop is not evidenced (guess), and the host can seed a
/// per-troop capacity instead.
pub const TROOP_INVENTORY_CAPACITY: i64 = TROOP_EQUIPMENT_SLOTS + TROOP_MAX_INVENTORY_ITEMS;

/// `tf_mounted` record flag (`header_troops.py:19`), read by `troop_is_mounted`.
pub const TF_MOUNTED: i64 = 0x0000_0400;
/// `tf_guarantee_horse` record flag (`header_troops.py:27`), read by `troop_is_guarantee_horse`.
pub const TF_GUARANTEE_HORSE: i64 = 0x0100_0000;
/// `tf_guarantee_ranged` record flag (`header_troops.py:29`), read by `troop_is_guarantee_ranged`.
pub const TF_GUARANTEE_RANGED: i64 = 0x0400_0000;

/// One occupied inventory slot of a troop (V03 `troop_*` inventory ops).
///
/// A slot holds one item kind with its modifier and stack amount. An empty
/// slot is simply absent from [`TroopState::inventory`]: reading an absent
/// slot yields item `-1` (Native checks `ge item_id 0` and clears with
/// `troop_set_inventory_slot ..., -1`, `module_game_menus.py:7895`), modifier
/// `0` (`imod_plain = 0`, `header_item_modifiers.py:1`) and amounts `0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TroopInventorySlot {
    pub item: i64,
    pub modifier: i64,
    pub amount: i64,
    pub max_amount: i64,
}

impl Default for TroopInventorySlot {
    fn default() -> Self {
        Self { item: -1, modifier: 0, amount: 0, max_amount: 0 }
    }
}

/// Recorded state of one troop (V03 `troop_*` property and inventory ops).
///
/// Like [`PartyState`], every field is a plain recording of the literal
/// values the ops were given (or host truth from [`Seed`]); nothing is derived
/// over time. Defaults: scalars 0, `health` 100 (a fresh hero is healthy;
/// Native heals with `troop_set_health ..., 100` and wounds with `0`,
/// `module_scripts.py:15359,20188`), `auto_equip` and `note_available` false,
/// empty maps/face keys, `inventory_capacity` [`TROOP_INVENTORY_CAPACITY`],
/// empty inventory. `flags` carries the kit `tf_*` record bits
/// (`header_troops.py:10-31`) and is only host-seedable (the kit has no
/// troop_set_flags op).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TroopState {
    /// `tf_*` record flags (`header_troops.py:10-31`), host-seeded.
    pub flags: i64,
    /// Gender/type from `troop_get_type` / `troop_set_type`
    /// (`tf_male` 0, `tf_female` 1, `tf_undead` 2; `header_troops.py:10-12`).
    pub gender: i64,
    /// Class from `troop_get_class` / `troop_set_class` (meaning unstated in the kit).
    pub class: i64,
    /// Relative health 0..100 (`troop_set_health`; default 100, guess).
    pub health: i64,
    /// `troop_set_age` slider position, recorded literally.
    pub age_slider: i64,
    /// `troop_set_auto_equip` toggle (default false, guess).
    pub auto_equip: bool,
    /// `troop_set_note_available` flag (default false).
    pub note_available: bool,
    /// Experience from `troop_get_xp` (host-seeded; default 0).
    pub xp: i64,
    /// Pool from `troop_add_proficiency_points` (default 0).
    pub proficiency_points: i64,
    /// Attribute levels raised by `troop_raise_attribute`, keyed by `ca_*` id
    /// (`header_troops.py:34-37`).
    pub attributes: BTreeMap<i64, i64>,
    /// Skill levels raised by `troop_raise_skill`, keyed by `skl_*` id.
    pub skills: BTreeMap<i64, i64>,
    /// Weapon proficiencies raised by `troop_raise_proficiency*`, keyed by
    /// `wpt_*` id (`header_troops.py:39-45`).
    pub proficiencies: BTreeMap<i64, i64>,
    /// Face-key strings: `[0]` first pair, `[1]` second pair (`alt != 0`).
    pub face_keys: [String; 2],
    /// Inventory slot count (default [`TROOP_INVENTORY_CAPACITY`]).
    pub inventory_capacity: i64,
    /// Occupied inventory slots keyed by absolute slot number
    /// (`0..TROOP_EQUIPMENT_SLOTS` equipment, the rest backpack).
    pub inventory: BTreeMap<i64, TroopInventorySlot>,
}

impl Default for TroopState {
    fn default() -> Self {
        Self {
            flags: 0,
            gender: 0,
            class: 0,
            health: 100,
            age_slider: 0,
            auto_equip: false,
            note_available: false,
            xp: 0,
            proficiency_points: 0,
            attributes: BTreeMap::new(),
            skills: BTreeMap::new(),
            proficiencies: BTreeMap::new(),
            face_keys: [String::new(), String::new()],
            inventory_capacity: TROOP_INVENTORY_CAPACITY,
            inventory: BTreeMap::new(),
        }
    }
}

/// Item slots an agent carries (kit `agent_get_item_slot` order, `header_operations.py:892`):
/// `0..=3` weapon1..weapon4, `4` head_armor, `5` body_armor, `6` leg_armor, `7` hand_armor.
pub const AGENT_ITEM_SLOTS: usize = 8;
/// Weapon/slot indices `0..=3` of [`AGENT_ITEM_SLOTS`] (`agent_equip_item` weapons).
pub const AGENT_WEAPON_SLOTS: i64 = 4;
/// `itp_type_*` item type ids (`header_items.py` / `kit-meta/easy/constants.json`)
/// the sim needs to place an `agent_equip_item` item in its item slot:
/// head/body/foot/hand armor (12..=15) have fixed armor slots 4..=7, every other
/// non-horse/animal type is treated as weapon-slot material (guess).
pub const ITP_TYPE_HORSE: i64 = 1;
pub const ITP_TYPE_HEAD_ARMOR: i64 = 12;
pub const ITP_TYPE_BODY_ARMOR: i64 = 13;
pub const ITP_TYPE_FOOT_ARMOR: i64 = 14;
pub const ITP_TYPE_HAND_ARMOR: i64 = 15;
pub const ITP_TYPE_ANIMAL: i64 = 19;

/// Unpacked `item_stats` parts read by the V06 `item_get_*` readers
/// (`header_items.py:133-273`, `kit-meta/records/items.toml:69-168`).
///
/// Every field is the module-system value before packing; readers mask each
/// part to its kit field width (`& 0xff`, `& 0xffff`, `& 0x3ff`, `& 0x3`)
/// because `item_stats` is a packed bit field. Shared storage
/// (`header_items.py:216-273`): horse speed / shield height / missile speed
/// read `shoot_speed`; horse scale / weapon length read `weapon_length`;
/// horse maneuver reads `speed_rating`; horse charge damage reads
/// `thrust_damage`; accuracy reads `leg_armor`; food quality reads
/// `head_armor`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ItemStats {
    /// 8-bit head armor, also read by `item_get_food_quality`.
    pub head_armor: i64,
    /// 8-bit body armor.
    pub body_armor: i64,
    /// 8-bit leg armor, also read by `item_get_accuracy`.
    pub leg_armor: i64,
    /// Stored 8-bit weight field `int(4 * kg)` (`header_items.py:165-172`);
    /// one quarter is 0.25 kg. `item_get_weight` scales it by the current
    /// `fixed_point_multiplier`: `quarters * multiplier / 4`.
    pub weight_quarters: i64,
    /// 8-bit difficulty.
    pub difficulty: i64,
    /// 16-bit hit points. The kit layout puts this at shift 40 and swing
    /// damage at shift 50, so bits 10..15 overlap swing damage (real item
    /// records never combine hit points with swing damage; kit quirk).
    pub hit_points: i64,
    /// 8-bit swing damage (low byte of the 10-bit damage field).
    pub swing_damage: i64,
    /// 2-bit swing damage type (`cut` 0, `pierce` 1, `blunt` 2;
    /// `header_items.py:128-130,146-150`).
    pub swing_damage_type: i64,
    /// 8-bit thrust damage, also read by `item_get_horse_charge_damage`.
    pub thrust_damage: i64,
    /// 2-bit thrust damage type (`header_items.py:128-130,146-150`).
    pub thrust_damage_type: i64,
    /// 10-bit weapon length, also read by `item_get_horse_scale`.
    pub weapon_length: i64,
    /// 8-bit speed rating, also read by `item_get_horse_maneuver`.
    pub speed_rating: i64,
    /// 10-bit shoot speed, also read by `item_get_missile_speed`,
    /// `item_get_horse_speed` and `item_get_shield_height`.
    pub shoot_speed: i64,
    /// 8-bit max ammo.
    pub max_ammo: i64,
    /// 8-bit abundance; the kit getter reads a stored 0 as 100
    /// (`header_items.py:266-270`).
    pub abundance: i64,
}

impl ItemStats {
    /// Unpacks a packed `item_stats` value with the kit bit layout
    /// (`header_items.py:137-156`; the u128 holds all 118 bits, unlike the
    /// engine's split words): head 0, body 8, leg 16, weight 24, difficulty
    /// 32, hit points 40/16, swing damage 50/8 plus type 58/2, thrust damage
    /// 60/8 plus type 68/2, weapon length 70/10, speed 80/8, shoot speed
    /// 90/10, max ammo 100/8, abundance 110/8.
    pub fn from_packed(packed: u128) -> Self {
        Self {
            head_armor: (packed & 0xff) as i64,
            body_armor: ((packed >> 8) & 0xff) as i64,
            leg_armor: ((packed >> 16) & 0xff) as i64,
            weight_quarters: ((packed >> 24) & 0xff) as i64,
            difficulty: ((packed >> 32) & 0xff) as i64,
            hit_points: ((packed >> 40) & 0xffff) as i64,
            swing_damage: ((packed >> 50) & 0xff) as i64,
            swing_damage_type: ((packed >> 58) & 0x3) as i64,
            thrust_damage: ((packed >> 60) & 0xff) as i64,
            thrust_damage_type: ((packed >> 68) & 0x3) as i64,
            weapon_length: ((packed >> 70) & 0x3ff) as i64,
            speed_rating: ((packed >> 80) & 0xff) as i64,
            shoot_speed: ((packed >> 90) & 0x3ff) as i64,
            max_ammo: ((packed >> 100) & 0xff) as i64,
            abundance: ((packed >> 110) & 0xff) as i64,
        }
    }

    /// Packs the parts into the kit `item_stats` layout (the inverse of
    /// [`ItemStats::from_packed`]); every part is masked to its field width.
    pub fn to_packed(&self) -> u128 {
        let mut packed: u128 = 0;
        packed |= (self.head_armor as u128) & 0xff;
        packed |= ((self.body_armor as u128) & 0xff) << 8;
        packed |= ((self.leg_armor as u128) & 0xff) << 16;
        packed |= ((self.weight_quarters as u128) & 0xff) << 24;
        packed |= ((self.difficulty as u128) & 0xff) << 32;
        packed |= ((self.hit_points as u128) & 0xffff) << 40;
        packed |= ((self.swing_damage as u128) & 0xff) << 50;
        packed |= ((self.swing_damage_type as u128) & 0x3) << 58;
        packed |= ((self.thrust_damage as u128) & 0xff) << 60;
        packed |= ((self.thrust_damage_type as u128) & 0x3) << 68;
        packed |= ((self.weapon_length as u128) & 0x3ff) << 70;
        packed |= ((self.speed_rating as u128) & 0xff) << 80;
        packed |= ((self.shoot_speed as u128) & 0x3ff) << 90;
        packed |= ((self.max_ammo as u128) & 0xff) << 100;
        packed |= ((self.abundance as u128) & 0xff) << 110;
        packed
    }
}

/// Recorded state of one mission-set agent for the V04 `agent_*` property, AI,
/// combat, animation and equipment ops (`header_operations.py:739-1134`).
///
/// Like [`TroopState`], every field is a plain recording of the literal value
/// an op wrote or host truth from [`Seed`]; nothing is simulated over time
/// (movement, animation playback, AI decisions and hit physics are engine-owned).
/// Defaults follow the kit's stated defaults where it gives one (hit points
/// 100, damage/speed/accuracy/reload/use modifiers 100 percent, aggressiveness
/// 100, horse speed factor 100, visibility on) and neutral zero/false/-1
/// otherwise; each non-obvious default is marked "guess" where it is read in
/// `ops.rs`. `active`, `alive`, `human`, `non_player`, `can_crouch` and
/// `interact_with_player` default true so an agent on the scene is a living
/// non-player human by default (guess); `player_id`, `horse`, `rider`,
/// `horse_item`, `attached_scene_prop`, `look_target_agent`, `ai_*_target` and
/// item slots default -1 (the "none" sentinels Native checks with `ge ... 0`,
/// `module_mission_templates.py:144-146,9652`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentState {
    // Presence / conditions (`agent_is_*`, `agent_is_alarmed`, ...)
    pub active: bool,
    pub alive: bool,
    pub wounded: bool,
    pub human: bool,
    pub ally: bool,
    pub non_player: bool,
    pub defender: bool,
    pub routed: bool,
    pub in_special_mode: bool,
    pub in_parried_animation: bool,
    pub alarmed: bool,
    /// `agent_is_in_line_of_sight`: terrain/occlusion are not modeled; the
    /// condition reads this seedable truth (default true, guess).
    pub line_of_sight: bool,
    // Identity / team
    pub troop: i64,
    pub party_id: i64,
    pub entry_no: i64,
    /// `agent_get_player_id`; -1 = AI / no player.
    pub player_id: i64,
    pub team: i64,
    pub group: i64,
    pub division: i64,
    pub class: i64,
    // Horse / rider
    pub is_horse: bool,
    /// `agent_get_item_id`: horses return their horse item id, others -1.
    pub horse_item: i64,
    /// `agent_get_horse`: -1 when not mounted.
    pub horse: i64,
    /// `agent_get_rider`: -1 when not a ridden horse.
    pub rider: i64,
    // Hit points and percentage modifiers (100 = normal)
    pub hp: i64,
    pub max_hp: i64,
    pub damage_modifier: i64,
    pub ranged_damage_modifier: i64,
    pub accuracy_modifier: i64,
    pub speed_modifier: i64,
    pub reload_speed_modifier: i64,
    pub use_speed_modifier: i64,
    pub horse_speed_factor: i64,
    pub speed_limit_kmh: i64,
    // Movement / targets / animation
    /// `agent_get_speed` x/y pair (raw units, the kit gives no unit).
    pub speed: Pos,
    pub look_position: Pos,
    pub look_target_agent: i64,
    pub look_target_position: Option<Pos>,
    pub scripted_mode: bool,
    pub scripted_destination: Pos,
    pub scripted_auto_z: bool,
    pub scripted_no_rethink: bool,
    pub scripted_no_attack: bool,
    pub run_away_destination: Option<Pos>,
    pub animation_lower: i64,
    pub animation_upper: i64,
    pub stand_animation: i64,
    pub walk_forward_animation: i64,
    pub animation_progress: i64,
    /// First argument of `agent_set_attack_action` (-2 = cleared).
    pub attack_action: i64,
    pub attack_hold: i64,
    /// Attack phase read by `agent_get_attack_action` (0 free .. 7 cancelling).
    pub attack_state: i64,
    /// First argument of `agent_set_defend_action` (-2 = cleared).
    pub defend_action: i64,
    pub defend_duration_ms: i64,
    /// Defend phase read by `agent_get_defend_action` (0 free, 1 parrying, 2 blocking).
    pub defend_state: i64,
    /// `agent_ai_get_behavior_target` (-1 = none).
    pub ai_behavior_target: i64,
    pub ai_move_target: i64,
    pub cached_enemies: Vec<i64>,
    pub aggressiveness: i64,
    pub always_attack_in_melee: bool,
    pub can_crouch: bool,
    pub interact_with_player: bool,
    pub kick_allowed: bool,
    /// 0 standing, 1 crouched.
    pub crouch_mode: i64,
    pub no_dynamics: bool,
    pub no_death_knock_down_only: bool,
    pub invulnerable_shield: bool,
    pub visible: bool,
    pub simple_behavior: i64,
    pub combat_state: i64,
    pub enemies_following: i64,
    /// `agent_get_time_elapsed_since_removed` raw value (unit not stated, guess seconds).
    pub time_elapsed_since_removed: i64,
    /// `agent_get_kill_count` values (host-seeded; the kit has no setter).
    pub kill_count: i64,
    pub wounded_count: i64,
    pub faded_out: bool,
    /// Last sound id `agent_play_sound` played; 0 after `agent_stop_sound`.
    pub sound: i64,
    pub rethink_count: u64,
    pub shield_refill_count: u64,
    pub ammo_refill_count: u64,
    // Attached scene prop and its offsets
    pub attached_scene_prop: i64,
    pub attached_scene_prop_x: i64,
    pub attached_scene_prop_y: i64,
    pub attached_scene_prop_z: i64,
    // Items and ammo
    /// Item id per slot (`AGENT_ITEM_SLOTS`); -1 empty.
    pub item_slots: [i64; AGENT_ITEM_SLOTS],
    pub item_modifiers: [i64; AGENT_ITEM_SLOTS],
    /// `agent_get_wielded_item` hand 0 (main) / 1 (off hand); -1 none.
    pub wielded_items: [i64; 2],
    /// Ammo per item id (`agent_set_ammo`; `agent_get_ammo*`).
    pub ammo_by_item: BTreeMap<i64, i64>,
    // Relations & offers
    /// Pairwise relation with other agents (-1 enemy, 0 neutral, 1 ally).
    pub relations: BTreeMap<i64, i64>,
    /// Offers received: offerer id -> expiry deadline in `Vm::mission_clock_ms`
    /// (`None` = infinite offer, duration 0).
    pub offers: BTreeMap<i64, Option<i64>>,
}

impl Default for AgentState {
    fn default() -> Self {
        Self {
            active: true,
            alive: true,
            wounded: false,
            human: true,
            ally: false,
            non_player: true,
            defender: false,
            routed: false,
            in_special_mode: false,
            in_parried_animation: false,
            alarmed: false,
            line_of_sight: true,
            troop: 0,
            party_id: 0,
            entry_no: 0,
            player_id: -1,
            team: 0,
            group: 0,
            division: 0,
            class: 0,
            is_horse: false,
            horse_item: -1,
            horse: -1,
            rider: -1,
            hp: 100,
            max_hp: 100,
            damage_modifier: 100,
            ranged_damage_modifier: 100,
            accuracy_modifier: 100,
            speed_modifier: 100,
            reload_speed_modifier: 100,
            use_speed_modifier: 100,
            horse_speed_factor: 100,
            speed_limit_kmh: 0,
            speed: Pos::default(),
            look_position: Pos::default(),
            look_target_agent: -1,
            look_target_position: None,
            scripted_mode: false,
            scripted_destination: Pos::default(),
            scripted_auto_z: false,
            scripted_no_rethink: false,
            scripted_no_attack: false,
            run_away_destination: None,
            animation_lower: 0,
            animation_upper: 0,
            stand_animation: 0,
            walk_forward_animation: 0,
            animation_progress: 0,
            attack_action: -2,
            attack_hold: 0,
            attack_state: 0,
            defend_action: -2,
            defend_duration_ms: 0,
            defend_state: 0,
            ai_behavior_target: -1,
            ai_move_target: -1,
            cached_enemies: Vec::new(),
            aggressiveness: 100,
            always_attack_in_melee: false,
            can_crouch: true,
            interact_with_player: true,
            kick_allowed: true,
            crouch_mode: 0,
            no_dynamics: false,
            no_death_knock_down_only: false,
            invulnerable_shield: false,
            visible: true,
            simple_behavior: 0,
            combat_state: 0,
            enemies_following: 0,
            time_elapsed_since_removed: 0,
            kill_count: 0,
            wounded_count: 0,
            faded_out: false,
            sound: 0,
            rethink_count: 0,
            shield_refill_count: 0,
            ammo_refill_count: 0,
            attached_scene_prop: -1,
            attached_scene_prop_x: 0,
            attached_scene_prop_y: 0,
            attached_scene_prop_z: 0,
            item_slots: [-1; AGENT_ITEM_SLOTS],
            item_modifiers: [0; AGENT_ITEM_SLOTS],
            wielded_items: [-1; 2],
            ammo_by_item: BTreeMap::new(),
            relations: BTreeMap::new(),
            offers: BTreeMap::new(),
        }
    }
}

/// Recorded mission-template entry overrides (`mission_tpl_entry_*`,
/// `header_operations.py:992-994`): the override flags word and the override
/// item ids added in call order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MissionTemplateEntry {
    pub override_flags: i64,
    pub override_items: Vec<i64>,
}

/// Recorded `dialog_box` / `tutorial_box` call (`header_operations.py:501-502`;
/// both share engine code 1120, the kit calls `tutorial_box` the deprecated
/// spelling of `dialog_box`). Dispatch only: nothing is drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogBoxRecord {
    pub text: String,
    pub title: String,
}

/// Recorded `question_box` call (`header_operations.py:503`): the question
/// text and the optional yes/no answer texts (`None` when the argument was
/// omitted).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionBoxRecord {
    pub text: String,
    pub yes: Option<String>,
    pub no: Option<String>,
}

/// Shown `tutorial_message` (`header_operations.py:504`): resolved text,
/// recorded colour and auto-close time (unit not stated by the kit, stored
/// literally). `Vm::tutorial_message` is `None` while the message is hidden.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TutorialMessageState {
    pub text: String,
    pub color: i64,
    pub auto_close_time: i64,
}

/// Recorded clickable-name store (`str_store_troop_name_link`,
/// `str_store_party_name_link`, `str_store_faction_name_link`,
/// `str_store_quest_name_link`, `str_store_info_page_name_link`;
/// `header_operations.py:1313-1317`). The engine's link markup is not
/// evidenced in the kit, so the sim writes the plain display name into the
/// string register (guess) and records the link target here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameLinkRecord {
    pub string_register: usize,
    /// `"troop"`, `"party"`, `"faction"`, `"quest"` or `"info_page"`.
    pub kind: &'static str,
    pub target_id: i64,
    pub name: String,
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
    /// An overlay operation named an id that was never minted (or was already
    /// removed with the presentation that owned it).
    InvalidOverlay { op: String, id: i64 },
    /// An overlay operation was applied to a widget kind that does not support
    /// it (for example `overlay_add_item` on a text overlay).
    OverlayKindMismatch { op: String, id: i64, kind: String, expected: &'static str },
    /// A numeric argument outside the meaning the kit gives it (negative
    /// duration, alpha outside 0..=255, display flag other than 0/1, ...).
    InvalidValue { op: String, arg: &'static str, value: i64 },
    /// `presentation_set_duration` requires an active presentation
    /// (`header_operations.py:365`); the sim refuses instead of recording a
    /// duration nothing owns.
    NoActivePresentation { op: String },
    UnbalancedBlock { op: String, pc: usize },
    StepLimitExceeded(usize),
    CallDepthExceeded(usize),
}

impl stdfmt::Display for SimError {
    fn fmt(&self, f: &mut stdfmt::Formatter<'_>) -> stdfmt::Result {
        match self {
            SimError::UnsupportedOp(op) => write!(f, "unsupported op {op}"),
            SimError::InvalidRange { op, low, high } => write!(f, "op '{op}' needs low < high, got [{low}, {high})"),
            SimError::UnknownScript(s) if s == "script id -1" => write!(f, "a procedure was run through a variable that holds none; ask first: `if judge <> none then`"),
            SimError::UnknownScript(s) => write!(f, "unknown script '{s}'"),
            SimError::BadArity { op, expected, got } => {
                write!(f, "op '{op}' expects {expected} args, got {got}")
            }
            SimError::BadTarget { op, arg } => write!(f, "op '{op}' cannot write to {arg}"),
            SimError::DivisionByZero { op } => write!(f, "division by zero in '{op}'"),
            SimError::InvalidShift { op, shift } => write!(f, "op '{op}' shift {shift} is outside 0..64"),
            SimError::InvalidOverlay { op, id } => write!(f, "op '{op}' refers to unknown overlay id {id}"),
            SimError::OverlayKindMismatch { op, id, kind, expected } => {
                write!(f, "op '{op}' cannot apply to {kind} overlay {id} (expects {expected})")
            }
            SimError::InvalidValue { op, arg, value } => {
                write!(f, "op '{op}' has invalid {arg} value {value}")
            }
            SimError::NoActivePresentation { op } => {
                write!(f, "op '{op}' needs an active presentation")
            }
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
    /// Faction colors `faction_get_color` reads (`faction_set_color` writes);
    /// an unseeded faction reads 0.
    pub faction_colors: BTreeMap<i64, i64>,
    /// Faction note visibility `faction_set_note_available` writes; an
    /// unseeded faction reads false.
    pub faction_note_available: BTreeMap<i64, bool>,
    /// Quest note visibility `quest_set_note_available` writes; an unseeded
    /// quest reads false.
    pub quest_note_available: BTreeMap<i64, bool>,
    /// Initial `scene_set_day_time` hour (`None` leaves the Vm value alone).
    pub scene_day_time: Option<i64>,
    /// `sf_*` scene flag bits per scene id (`header_scenes.py:13-19`), read by
    /// `scene_allows_mounted_units`; an unseeded scene reads flags 0.
    pub scene_flags: BTreeMap<i64, i64>,
    /// Static scene item placements per item id (`scene_item_get_*`), in
    /// `instance_no` order. Handles are minted for these at apply time.
    pub scene_item_positions: BTreeMap<i64, Vec<Pos>>,
    /// Spawned scene item placements per item id (`scene_spawned_item_get_*`),
    /// in `instance_no` order. Handles are minted at apply time.
    pub scene_spawned_item_positions: BTreeMap<i64, Vec<Pos>>,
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
    /// Recorded campaign state per party (V02 `party_*` property ops). A
    /// missing party reads [`PartyState::default`].
    pub party_states: BTreeMap<i64, PartyState>,
    /// Attachment links child party -> host party, as `party_attach_to_party`
    /// records them (unattached parties read -1).
    pub party_attachments: BTreeMap<i64, i64>,
    /// Recorded troop state (V03 `troop_*` property/inventory ops). A missing
    /// troop reads [`TroopState::default`].
    pub troop_states: BTreeMap<i64, TroopState>,
    /// Upgrade tree of each troop, keyed by `(troop_id, upgrade_path)` where
    /// path 0/1 is the first/second node (`header_operations.py:635`); a
    /// missing node reads -1.
    pub troop_upgrades: BTreeMap<(i64, i64), i64>,
    /// Item values read by `item_get_value` and used for the `reg0` cost of
    /// `troop_remove_items`; an unseeded item reads 0.
    pub item_values: BTreeMap<i64, i64>,
    /// `item_flags` record value per item (`module_items.py:16`): low byte
    /// `itp_type_*` type plus `itp_*` property bits (`header_items.py:13-107`).
    /// Read by `item_has_property`; `item_get_type` falls back to the low
    /// byte when `item_types` has no entry.
    pub item_flags: BTreeMap<i64, i64>,
    /// `item_capabilities` bit mask per item (`module_items.py:17`,
    /// `header_items.py:278-368`; `itcf_*` single bits and `itc_*`
    /// combinations), read by `item_has_capability`.
    pub item_capabilities: BTreeMap<i64, i64>,
    /// Current player profile face keys (`[0]` first, `[1]` second) that
    /// `troop_set_face_key_from_current_profile` copies; `None` leaves the Vm
    /// value alone (empty strings by default).
    pub profile_face_keys: Option<[String; 2]>,
    /// Seed for the deterministic random stream (`store_random*`); `None`
    /// keeps the fixed default stream, so an unseeded `Vm` is reproducible.
    pub rng_seed: Option<i64>,
    /// Recorded agent state (V04 `agent_*` ops). A missing agent reads
    /// [`AgentState::default`].
    pub agent_states: BTreeMap<i64, AgentState>,
    /// `itp_type_*` item type per item id (`kit-meta/easy/constants.json`);
    /// `agent_equip_item` uses it to pick the armor slot (4..7) or a weapon
    /// slot (0..3); an unseeded item falls back to the first empty weapon slot.
    /// `item_get_type` reads it, falling back to the low byte of `item_flags`.
    pub item_types: BTreeMap<i64, i64>,
    /// `modifier_bits` per item: a mask of `imodbit_*` powers of two
    /// (`header_item_modifiers.py:46-88`), tested by `item_has_modifier`
    /// with `1 << imod_*` (the modifier index, not the bit value).
    pub item_modifier_bits: BTreeMap<i64, i64>,
    /// `sold_in` faction list per item (`module_items.py:23`), tested for
    /// membership by `item_has_faction`.
    pub item_factions: BTreeMap<i64, Vec<i64>>,
    /// Unpacked `item_stats` parts per item; an unseeded item reads
    /// [`ItemStats::default`] (all zero, so `item_get_abundance` reads 100).
    pub item_stats: BTreeMap<i64, ItemStats>,
    /// Truth `mission_tpl_are_all_agents_spawned` reads (default false).
    pub mission_all_agents_spawned: bool,
    /// Player usernames `str_store_player_username` reads per player id; an
    /// unseeded player reads empty.
    pub player_usernames: BTreeMap<i64, String>,
    /// Face-key pairs `str_store_player_face_keys` reads per player id (first
    /// pair is stored; player 0 falls back to `profile_face_keys[0]`).
    pub player_face_keys: BTreeMap<i64, [String; 2]>,
    /// Server name `str_store_server_name` reads (`None` leaves the Vm value).
    pub server_name: Option<String>,
    /// Server password `str_store_server_password` reads (`None` leaves it).
    pub server_password: Option<String>,
    /// Welcome message `str_store_welcome_message` reads (`None` leaves it).
    pub welcome_message: Option<String>,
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

    /// Seeds the color `faction_get_color` reads for `faction`.
    pub fn faction_color(mut self, faction: i64, color: i64) -> Self {
        self.faction_colors.insert(faction, color);
        self
    }

    /// Seeds the note visibility `faction_set_note_available` records for `faction`.
    pub fn faction_note_available(mut self, faction: i64, available: bool) -> Self {
        self.faction_note_available.insert(faction, available);
        self
    }

    /// Seeds the note visibility `quest_set_note_available` records for `quest`.
    pub fn quest_note_available(mut self, quest: i64, available: bool) -> Self {
        self.quest_note_available.insert(quest, available);
        self
    }

    /// Seeds the initial `scene_set_day_time` hour.
    pub fn scene_day_time(mut self, hour: i64) -> Self {
        self.scene_day_time = Some(hour);
        self
    }

    /// Seeds the `sf_*` scene flag bits of `scene`.
    pub fn scene_flags(mut self, scene: i64, flags: i64) -> Self {
        self.scene_flags.insert(scene, flags);
        self
    }

    /// Appends one static scene item placement of `item` at `pos`; instances
    /// are numbered in call order.
    pub fn scene_item(mut self, item: i64, pos: Pos) -> Self {
        self.scene_item_positions.entry(item).or_default().push(pos);
        self
    }

    /// Appends one spawned scene item placement of `item` at `pos`; instances
    /// are numbered in call order.
    pub fn scene_spawned_item(mut self, item: i64, pos: Pos) -> Self {
        self.scene_spawned_item_positions.entry(item).or_default().push(pos);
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

    /// Records a complete [`PartyState`] for `party` (overwrites the entry
    /// this seed had built for that party).
    pub fn party_state(mut self, party: i64, state: PartyState) -> Self {
        self.party_states.insert(party, state);
        self
    }

    /// Seeds the template id read by `party_get_template_id` (0 = `pt_none`).
    pub fn party_template(mut self, party: i64, template_id: i64) -> Self {
        self.party_states.entry(party).or_default().template_id = template_id;
        self
    }

    /// Seeds the current town read by `party_get_cur_town` / the in-town
    /// conditions (-1 = not in any town).
    pub fn party_cur_town(mut self, party: i64, town: i64) -> Self {
        self.party_states.entry(party).or_default().cur_town = town;
        self
    }

    /// Seeds the terrain id read by `party_get_current_terrain`.
    pub fn party_terrain(mut self, party: i64, terrain: i64) -> Self {
        self.party_states.entry(party).or_default().current_terrain = terrain;
        self
    }

    /// Seeds the skill level read by `party_get_skill_level`.
    pub fn party_skill(mut self, party: i64, skill_no: i64, level: i64) -> Self {
        self.party_states.entry(party).or_default().skills.insert(skill_no, level);
        self
    }

    /// Seeds the companion and prisoner capacities the free-capacity getters
    /// subtract the recorded roster totals from.
    pub fn party_capacity(mut self, party: i64, companions: i64, prisoners: i64) -> Self {
        let state = self.party_states.entry(party).or_default();
        state.companion_capacity = companions;
        state.prisoner_capacity = prisoners;
        self
    }

    /// Seeds the battle opponent read by `party_get_battle_opponent` (-1 = no
    /// battle). Only this party's side of the pair is written; call twice for
    /// a symmetric pair.
    pub fn party_battle_opponent(mut self, party: i64, opponent: i64) -> Self {
        self.party_states.entry(party).or_default().battle_opponent = opponent;
        self
    }

    /// Seeds an attachment link child -> host, as `party_attach_to_party`
    /// records it.
    pub fn party_attachment(mut self, child: i64, host: i64) -> Self {
        self.party_attachments.insert(child, host);
        self
    }

    /// Records a complete [`TroopState`] for `troop` (overwrites the entry
    /// this seed had built for that troop).
    pub fn troop_state(mut self, troop: i64, state: TroopState) -> Self {
        self.troop_states.insert(troop, state);
        self
    }

    /// Seeds the `tf_*` record flags read by the mounted/guarantee conditions.
    pub fn troop_flags(mut self, troop: i64, flags: i64) -> Self {
        self.troop_states.entry(troop).or_default().flags = flags;
        self
    }

    /// Seeds the relative health read by `troop_is_wounded`.
    pub fn troop_health(mut self, troop: i64, health: i64) -> Self {
        self.troop_states.entry(troop).or_default().health = health;
        self
    }

    /// Seeds the experience `troop_get_xp` reads.
    pub fn troop_xp(mut self, troop: i64, xp: i64) -> Self {
        self.troop_states.entry(troop).or_default().xp = xp;
        self
    }

    /// Seeds the inventory capacity `troop_get_inventory_capacity` reports.
    pub fn troop_inventory_capacity(mut self, troop: i64, capacity: i64) -> Self {
        self.troop_states.entry(troop).or_default().inventory_capacity = capacity;
        self
    }

    /// Seeds one occupied inventory slot (amount 1, max amount 1).
    pub fn troop_inventory_slot(mut self, troop: i64, slot_no: i64, item: i64, modifier: i64) -> Self {
        self.troop_states.entry(troop).or_default().inventory.insert(
            slot_no,
            TroopInventorySlot { item, modifier, amount: 1, max_amount: 1 },
        );
        self
    }

    /// Seeds upgrade node `path` (0 first, 1 second) of `troop` to `target`.
    pub fn troop_upgrade(mut self, troop: i64, path: i64, target: i64) -> Self {
        self.troop_upgrades.insert((troop, path), target);
        self
    }

    /// Seeds the value `troop_remove_items` multiplies into its `reg0` cost.
    pub fn item_value(mut self, item: i64, value: i64) -> Self {
        self.item_values.insert(item, value);
        self
    }

    /// Seeds the current player profile face keys.
    pub fn profile_face_keys(mut self, first: impl Into<String>, second: impl Into<String>) -> Self {
        self.profile_face_keys = Some([first.into(), second.into()]);
        self
    }

    /// Seeds the deterministic random stream (see `Vm::next_rand_u64`).
    pub fn rng_seed(mut self, seed: i64) -> Self {
        self.rng_seed = Some(seed);
        self
    }

    /// Records a complete [`AgentState`] for `agent` (overwrites the entry
    /// this seed had built for that agent).
    pub fn agent_state(mut self, agent: i64, state: AgentState) -> Self {
        self.agent_states.insert(agent, state);
        self
    }

    /// Seeds the `itp_type_*` type of `item` (used by `agent_equip_item` and
    /// `item_get_type`).
    pub fn item_type(mut self, item: i64, item_type: i64) -> Self {
        self.item_types.insert(item, item_type);
        self
    }

    /// Seeds the `item_flags` record value of `item` (low byte type plus
    /// `itp_*` property bits), read by `item_has_property`.
    pub fn item_flags(mut self, item: i64, flags: i64) -> Self {
        self.item_flags.insert(item, flags);
        self
    }

    /// Seeds the `item_capabilities` mask of `item` (`itcf_*`/`itc_*` bits),
    /// read by `item_has_capability`.
    pub fn item_capabilities(mut self, item: i64, capabilities: i64) -> Self {
        self.item_capabilities.insert(item, capabilities);
        self
    }

    /// Seeds the `modifier_bits` mask of `item` (`imodbit_*` bits), tested
    /// with `1 << imod_*` by `item_has_modifier`.
    pub fn item_modifier_bits(mut self, item: i64, bits: i64) -> Self {
        self.item_modifier_bits.insert(item, bits);
        self
    }

    /// Replaces the `sold_in` faction list of `item`, tested by
    /// `item_has_faction`.
    pub fn item_factions(mut self, item: i64, factions: Vec<i64>) -> Self {
        self.item_factions.insert(item, factions);
        self
    }

    /// Appends `faction` to the `sold_in` faction list of `item`.
    pub fn item_faction(mut self, item: i64, faction: i64) -> Self {
        self.item_factions.entry(item).or_default().push(faction);
        self
    }

    /// Seeds the unpacked [`ItemStats`] of `item`, read by the V06
    /// `item_get_*` stat readers.
    pub fn item_stats(mut self, item: i64, stats: ItemStats) -> Self {
        self.item_stats.insert(item, stats);
        self
    }

    /// Seeds the truth `mission_tpl_are_all_agents_spawned` reads.
    pub fn all_agents_spawned(mut self, value: bool) -> Self {
        self.mission_all_agents_spawned = value;
        self
    }

    /// Seeds the username `str_store_player_username` reads for `player`.
    pub fn player_username(mut self, player: i64, username: impl Into<String>) -> Self {
        self.player_usernames.insert(player, username.into());
        self
    }

    /// Seeds the face-key pair `str_store_player_face_keys` reads for `player`.
    pub fn player_face_keys(mut self, player: i64, first: impl Into<String>, second: impl Into<String>) -> Self {
        self.player_face_keys.insert(player, [first.into(), second.into()]);
        self
    }

    /// Seeds the text `str_store_server_name` reads.
    pub fn server_name(mut self, name: impl Into<String>) -> Self {
        self.server_name = Some(name.into());
        self
    }

    /// Seeds the text `str_store_server_password` reads.
    pub fn server_password(mut self, password: impl Into<String>) -> Self {
        self.server_password = Some(password.into());
        self
    }

    /// Seeds the text `str_store_welcome_message` reads.
    pub fn welcome_message(mut self, text: impl Into<String>) -> Self {
        self.welcome_message = Some(text.into());
        self
    }
}

/// One presentation overlay as the `create_*_overlay` ops mint it and the
/// `overlay_set_*` ops mutate it: recorded dispatch state only (the sim
/// never renders), snapshotting string-register text and position
/// registers at call time, like the mission-camera recording. Overlay ids
/// are sim-assigned (1, 2, … in creation order); the engine's own handle
/// values are opaque to scripts, which only pass them back. Overlays created
/// while a presentation is active belong to it (`presentation`); closing the
/// presentation (`presentation_set_duration 0`, a new `start_presentation`,
/// or elapsed duration in [`Vm::presentation_frame`]) removes them and their
/// ids stay retired.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Overlay {
    /// Creation kind (`text`, `mesh`, `slider`, … — the op name between
    /// `create_` and `_overlay`).
    pub kind: String,
    /// Creation order / paint layer (1-based, equal to the minted id): a
    /// larger layer was created later and is drawn above earlier overlays.
    /// Guess: the kit gives no z-order parameter, creation order is the only
    /// order Native code uses.
    pub layer: i64,
    /// The presentation that was active when the overlay was minted (`None`
    /// for overlays created outside a presentation). Closing that presentation
    /// destroys these overlays.
    pub presentation: Option<i64>,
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
    /// True once `overlay_set_color` wrote [`Overlay::color`]: the recorded zero is then an
    /// explicit black `#000000`, not "no colour set" (the layout model's white-plane default).
    pub color_set: bool,
    pub alpha: i64,
    /// True once `overlay_set_alpha` wrote [`Overlay::alpha`]: the recorded zero is then fully
    /// transparent, not the engine's unset opaque default.
    pub alpha_set: bool,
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

/// The five presentation trigger bodies the compiler lowers a `screen`
/// declaration to (`ti_on_presentation_*`, `header_operations.py` /
/// `header_triggers.py`): `on load`, `on run`, `on event_state_change`,
/// `on mouse_enter_leave` and `on mouse_press`. Register them with
/// [`Vm::register_presentation`]; `start_presentation` /
/// `start_background_presentation` then run `on_load` (which creates the
/// overlays and sets the duration), and [`Vm::presentation_frame`] /
/// [`Vm::presentation_event_state_change`] / [`Vm::presentation_mouse_enter_leave`]
/// / [`Vm::presentation_mouse_press`] run the others with the trigger
/// parameters the kit documents (`docs/bilgi/UI_ENVANTER.md` §2).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PresentationTriggers {
    pub on_load: Vec<Op>,
    pub on_run: Vec<Op>,
    pub on_event_state_change: Vec<Op>,
    pub on_mouse_enter_leave: Vec<Op>,
    pub on_mouse_press: Vec<Op>,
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

/// Which family minted a [`PropInstance`] handle. Scene items and spawned
/// items are addressed through `prop_instance_*` position/text ops in Native
/// (`module_scripts.py:46389-46390`, `module_mission_templates.py:5021-5024`)
/// but must not be counted as scene-prop kinds by `scene_prop_get_num_instances`
/// or rewritten by `replace_scene_props` (guess: one handle table with an
/// origin tag stands in for the engine's separate handle spaces).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PropOrigin {
    #[default]
    SceneProp,
    SceneItem,
    SpawnedItem,
}

/// One scene-prop instance as the `scene_prop_*` / `prop_instance_*` ops
/// address it: recorded state only (positions are snapshots, animation
/// and dynamics are recorded dispatches — nothing is simulated over
/// time, matching the party-AI recording discipline).
#[derive(Debug, Clone, PartialEq)]
pub struct PropInstance {
    /// Handle family that minted this record ([`PropOrigin`]).
    pub origin: PropOrigin,
    /// Scene-prop kind id this instance belongs to (for scene items /
    /// spawned items: the item kind id).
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
    /// `scene_prop_enable_after_time` record: `(raw value, due mission time
    /// in ms)`. The kit meaning is low confidence (`d`, unit unstated); the
    /// due time assumes the Native comment's 1/100 s (`module_scripts.py:7450`
    /// passes 400 for "#4 seconds") = `mission_clock_ms + value * 10` (guess).
    /// Recorded only; nothing toggles automatically.
    pub enable_after: Option<(i64, i64)>,
    /// Last vertex-deformation animation (`prop_instance_deform_*`), or `None`.
    pub deform: Option<PropDeform>,
    /// Sub-mesh materials set by `prop_instance_set_material`: key is the
    /// sub-mesh number (-1 = all meshes), value is the material name snapshot.
    pub materials: BTreeMap<i64, String>,
}

impl Default for PropInstance {
    fn default() -> Self {
        Self {
            origin: PropOrigin::SceneProp,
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
            enable_after: None,
            deform: None,
            materials: BTreeMap::new(),
        }
    }
}

/// One vertex-deformation dispatch (`prop_instance_deform_*`,
/// `header_operations.py:1368-1372`). `duration_ms` is the kit's 1/1000 s
/// value; `start_ms` is `Vm::mission_clock_ms` when the call was recorded.
/// Nothing is interpolated in the background: frame/progress getters compute
/// from the mission clock on demand (guess where the kit is silent).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PropDeform {
    /// `"to_time"`, `"range"` or `"cycle_loop"`.
    pub mode: String,
    pub start_frame: i64,
    pub end_frame: i64,
    pub duration_ms: i64,
    pub value: i64,
    pub start_ms: i64,
}

/// Decoded face-key record attached to one string register by
/// `face_keys_set_*` / `face_keys_get_*` (`header_operations.py:1410-1425`).
/// The kit documents the field names and the morph-key range 0..=7, not the
/// engine's packed encoding; the sim records the decoded fields per string
/// register instead of bit-packing the text (guess).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FaceKeyState {
    pub age: i64,
    pub beard: i64,
    pub face_texture: i64,
    pub hair: i64,
    pub hair_color: i64,
    pub hair_texture: i64,
    pub skin_color: i64,
    pub morph: [i64; 8],
}

/// Recorded player state (`player_*`, `profile_*`, `set_player_troop`).
/// Defaults are neutral zeros; `active` is true once an op touches the player
/// (a never-touched id other than the local player 0 reads inactive).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerState {
    pub active: bool,
    pub team_no: i64,
    pub troop_id: i64,
    pub agent_id: i64,
    pub banner_id: i64,
    pub score: i64,
    pub kill_count: i64,
    pub death_count: i64,
    pub is_admin: bool,
    pub is_muted: bool,
    pub mute_for_everyone: bool,
    pub ping: i64,
    pub gender: i64,
    pub unique_id: i64,
    pub is_busy_with_menus: bool,
    pub value_of_original_items: i64,
    pub spawn_items: BTreeMap<i64, i64>,
    pub picked_up_items: BTreeMap<i64, i64>,
    pub face_keys: [String; 2],
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            active: true,
            team_no: 0,
            troop_id: 0,
            agent_id: 0,
            banner_id: 0,
            score: 0,
            kill_count: 0,
            death_count: 0,
            is_admin: false,
            is_muted: false,
            mute_for_everyone: false,
            ping: 0,
            gender: 0,
            unique_id: 0,
            is_busy_with_menus: false,
            value_of_original_items: 0,
            spawn_items: BTreeMap::new(),
            picked_up_items: BTreeMap::new(),
            face_keys: [String::new(), String::new()],
        }
    }
}

/// Recorded team-order state for one `(team_no, sub_class)` pair
/// (`team_give_order`, `team_*_order`, `team_set_order_position`). Fields
/// without a setter op are host-seedable here and default 0.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TeamOrderState {
    pub order_id: i64,
    pub position: Pos,
    pub hold_fire: i64,
    pub movement_order: i64,
    pub riding_order: i64,
    pub weapon_usage_order: i64,
    pub gap_distance: i64,
}

/// Recorded server option snapshot (`server_get_*` / `server_set_*`).
/// Defaults are neutral zeros (the kit does not state defaults; guess).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServerState {
    pub add_to_game_servers_list: i64,
    pub anti_cheat: i64,
    pub changing_game_type_allowed: i64,
    pub combat_speed: i64,
    pub control_block_dir: i64,
    pub friendly_fire: i64,
    pub damage_friend_ratio: i64,
    pub damage_self_ratio: i64,
    pub ghost_mode: i64,
    pub max_num_players: i64,
    pub melee_friendly_fire: i64,
    pub renaming_server_allowed: i64,
    pub log: Vec<String>,
}

/// One recorded multiplayer send dispatch (`multiplayer_send_*`). Nothing is
/// transmitted: `to` is `None` for a *_to_server call and `Some(player)` for a
/// *_to_player call; `values` holds numeric payloads and `text` a resolved
/// string payload.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MpMessage {
    pub to: Option<i64>,
    pub kind: String,
    pub message_type: i64,
    pub values: Vec<i64>,
    pub text: Option<String>,
}

/// Recorded campaign option values (`options_get_*` / `options_set_*` and the
/// `game_*`/difficulty flags). Defaults are 0 because the kit states no
/// defaults; hosts/tests seed the fields directly when a non-zero default is
/// desired (guess).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OptionsState {
    pub battle_size: i64,
    pub campaign_ai: i64,
    pub combat_ai: i64,
    pub combat_speed: i64,
    pub damage_to_friends: i64,
    pub damage_to_player: i64,
    pub ironman_allowed: i64,
    pub auto_save_calls: i64,
    pub reduce_campaign_ai: i64,
    pub average_game_difficulty: i64,
    pub trial_version: bool,
    pub edit_mode_enabled: bool,
    pub meta_mission: bool,
    pub auto_set_meta_mission_committed: bool,
    pub in_multiplayer_mode: bool,
}

/// Recorded item/troop detail panel shown by `show_item_details*` /
/// `show_troop_details` until `close_item_details`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ItemDetails {
    /// `"item"`, `"item_modifier"` or `"troop"`.
    pub kind: String,
    pub item: i64,
    pub modifier: i64,
    pub troop: i64,
    pub position: Pos,
    pub price: i64,
}

/// One add_*_note_* entry: optional text (None for from_dialog) and value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NoteRecord {
    pub text: Option<String>,
    pub value: i64,
}

/// One recorded `add_missile` (position also carries direction, kit `:921`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MissileRecord {
    pub agent: i64,
    pub position: Pos,
    pub speed_fp: i64,
    pub weapon_item: i64,
    pub weapon_modifier: i64,
    pub missile_item: i64,
    pub missile_modifier: i64,
}

/// One `spawn_item` / `spawn_item_without_refill` record.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SpawnedItemRecord {
    pub handle: i64,
    pub item: i64,
    pub modifier: i64,
    pub seconds_before_pruning: i64,
    pub without_refill: bool,
}

/// V09 recorded state (remaining kit families: map/math/core, screen/UI
/// input, players, multiplayer/server/team, options, geometry/time, sound,
/// graphics/particles, prop deform, spawn/battle, quest/encounter, economy
/// helpers). All fields are plain recording of literal op values or
/// host-seeded truth; nothing renders, plays audio, transmits or simulates
/// physics over time.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct V09State {
    // Screen / UI input
    pub current_screen: String,
    pub screen_args: Vec<i64>,
    pub screen_quit: bool,
    pub item_details: Option<ItemDetails>,
    pub order_menu_open: bool,
    pub context_menu_items: Vec<(String, i64)>,
    pub menu_option_disabled_count: u32,
    pub background_mesh: i64,
    pub current_color: (i64, i64, i64),
    pub zoom_amount_fp: i64,
    pub zoom_disabled: bool,
    pub passage_menu: i64,
    pub repeat_object: i64,
    pub conversation_active: bool,
    pub conversation_agent: i64,
    pub conversation_troop: i64,
    pub cur_item_meshes: Vec<(String, i64, i64)>,
    pub cur_item_materials: Vec<(String, i64, i64, i64)>,
    pub keys_down: BTreeSet<i64>,
    pub keys_clicked: BTreeSet<i64>,
    pub game_keys_down: BTreeSet<i64>,
    pub game_keys_clicked: BTreeSet<i64>,
    pub game_key_names: BTreeMap<i64, String>,
    pub omitted_keys_once: BTreeSet<i64>,
    pub mouse_position: Pos,
    pub mouse_world_camera: Pos,
    pub mouse_world_projection: Pos,
    pub screen_projection: Pos,
    pub face_keys: BTreeMap<usize, FaceKeyState>,
    // Players / profile
    pub players: BTreeMap<i64, PlayerState>,
    pub profile_banner_id: i64,
    // Teams / multiplayer / server
    pub team_factions: BTreeMap<i64, i64>,
    pub team_scores: BTreeMap<i64, i64>,
    pub team_bot_kills: BTreeMap<i64, i64>,
    pub team_bot_deaths: BTreeMap<i64, i64>,
    pub team_leaders: BTreeMap<i64, i64>,
    pub team_relations: BTreeMap<(i64, i64), i64>,
    pub team_order_listeners: BTreeSet<(i64, i64)>,
    pub team_orders: BTreeMap<(i64, i64), TeamOrderState>,
    pub server: ServerState,
    pub mp_messages: Vec<MpMessage>,
    pub mp_actions: Vec<(String, Vec<i64>)>,
    pub mp_saved_ban_info: bool,
    pub mp_mode: bool,
    pub mp_is_server: bool,
    pub mp_dedicated_server: bool,
    pub mp_my_player: i64,
    pub mp_my_gold: i64,
    pub mp_my_team: i64,
    pub mp_my_troop: i64,
    pub mp_max_players: i64,
    pub mp_spawn_point: i64,
    pub mp_last_mission: Option<(i64, i64, bool)>,
    // Options / settings
    pub options: OptionsState,
    // Geometry / time / misc
    pub scene_min: Pos,
    pub scene_max: Pos,
    pub ground_z_um: i64,
    pub line_of_sight_clear: bool,
    pub trigger_object_position: Pos,
    pub level_boundaries: BTreeMap<i64, i64>,
    pub operation_set_version: i64,
    pub physics_delta_time_fp: i64,
    pub position_delta: (i64, i64, i64),
    pub rest_calls: Vec<(String, i64, i64, i64)>,
    // Sound / music
    pub music_culture: i64,
    pub music_situation: i64,
    pub cue_track: i64,
    pub track: i64,
    pub track_options: i64,
    pub last_sound_channel: i64,
    pub next_sound_channel: i64,
    pub stop_all_sounds_calls: u32,
    pub stopped_sound_channels: Vec<i64>,
    pub sound_dispatches: Vec<(String, i64, i64, Option<Pos>)>,
    // Graphics / light / shader / particles
    pub cloud_amount: i64,
    pub haze_amount: i64,
    pub ambient_light: (i64, i64, i64),
    pub ground_ambient_light: (i64, i64, i64),
    pub sun_light: (i64, i64, i64),
    pub shader_ints: BTreeMap<String, i64>,
    pub shader_floats: BTreeMap<String, i64>,
    pub shader_float4s: BTreeMap<String, [i64; 4]>,
    pub shader_float4x4s: BTreeMap<String, [i64; 12]>,
    pub fog_distance: i64,
    pub fog_color: i64,
    pub rain_type: i64,
    pub rain_strength: i64,
    pub skybox: (i64, i64),
    pub river_mud: bool,
    pub postfx_calls: u32,
    pub shadow_rebuild_calls: u32,
    pub point_lights: Vec<(i64, i64)>,
    pub point_lights_to_entity: Vec<(i64, i64)>,
    pub ai_mesh_face_groups: BTreeMap<i64, bool>,
    pub particle_systems_added: Vec<(i64, Option<Pos>)>,
    pub particle_bursts: Vec<(i64, Pos, i64, bool)>,
    pub particle_emits: Vec<(i64, i64, i64)>,
    // Spawn / battle / scene visitors
    pub mission_result: i64,
    pub finish_mission_delay: Option<i64>,
    pub mission_finished: bool,
    pub party_battle_mode: bool,
    pub battle_advantage: i64,
    pub battle_end_calls: u32,
    pub camera_first_person: bool,
    pub camera_follow_party: i64,
    pub cheer_at_no_enemy: i64,
    pub jump_entry: i64,
    pub spawn_position: Pos,
    pub spawn_radius: i64,
    pub spawn_effector_scene_prop_id: i64,
    pub spawn_effector_scene_prop_kind: BTreeMap<i64, i64>,
    pub entry_positions: BTreeMap<i64, Pos>,
    pub entry_auto_generated: BTreeMap<i64, bool>,
    pub reinforcements: BTreeMap<i64, i64>,
    pub visitor_placements: BTreeMap<i64, (i64, i64, i64, i64)>,
    pub site_troops: Vec<(i64, i64, i64)>,
    pub spawned_items: Vec<SpawnedItemRecord>,
    pub spawned_props: Vec<i64>,
    pub spawned_parties: Vec<(i64, i64)>,
    pub next_spawn_agent_id: i64,
    pub next_spawn_party_id: i64,
    pub next_item_instance_no: i64,
    pub missiles: Vec<MissileRecord>,
    pub spawned_horses: Vec<(i64, i64, i64)>,
    pub casualty_inflicts: Vec<(i64, i64, i64)>,
    pub distributed_parties: Vec<(i64, i64)>,
    pub own_troop_kill_count: i64,
    pub own_troop_wounded_count: i64,
    pub main_hero_fallen_flag: bool,
    /// Damage a script dealt since the host last took it: `(deliverer, victim)`.
    pub blows: Vec<(i64, i64)>,
    pub race_completed: bool,
    // Quest / encounter / notes / achievements
    pub notes: BTreeMap<(String, i64, i64), NoteRecord>,
    pub reward_xp: i64,
    pub achievement_stats: BTreeMap<(i64, i64), i64>,
    pub unlocked_achievements: BTreeSet<i64>,
    pub quest_texts: BTreeMap<i64, String>,
    pub quest_givers: BTreeMap<i64, String>,
    pub quest_text_setups: BTreeSet<i64>,
    pub partner_quest: i64,
    pub partner_faction: i64,
    pub encountered_party: i64,
    pub encountered_party2: i64,
    pub encountered_party_attacker: bool,
    pub encounter_active: bool,
    pub encounter_attack_calls: u32,
    pub leave_encounter_calls: u32,
    pub entering_town_id: i64,
    // Economy / party helpers
    pub party_gold: BTreeMap<i64, i64>,
    pub price_rate_items: BTreeMap<i64, i64>,
    pub price_rate_types: BTreeMap<i64, i64>,
    pub item_probabilities: BTreeMap<i64, i64>,
    pub merchandise_max_value: i64,
    pub merchandise_modifier_quality: i64,
    pub mercenary_source_party: i64,
    pub party_creation_min: i64,
    pub party_creation_max: i64,
    pub troop_values: BTreeMap<i64, i64>,
    pub party_disabled: BTreeSet<i64>,
    pub created_parties: BTreeMap<i64, i64>,
    pub destroyed_parties: BTreeMap<i64, i64>,
    pub destroyed_by_player_parties: BTreeMap<i64, i64>,
}

impl V09State {
    fn new() -> Self {
        Self {
            next_spawn_agent_id: 1,
            next_spawn_party_id: 1,
            next_item_instance_no: 1,
            line_of_sight_clear: true,
            camera_follow_party: -1,
            partner_quest: -1,
            partner_faction: -1,
            encountered_party: -1,
            encountered_party2: -1,
            entering_town_id: -1,
            ..Default::default()
        }
    }
}

/// Warband Module System virtual machine.
#[derive(Debug, Clone)]
pub struct Vm {
    /// Set when a whole module is loaded (`uw play`); see [`host::Host`].
    pub host: Option<host::Host>,
    /// Registered scripts by bare name. The op list sits behind an `Arc` so a
    /// `call_script` clones a pointer, not the whole op list, on every call
    /// (the clone used to be the full `Vec<Op>`); the frame borrows through it
    /// while the `Vm` stays mutably borrowed for the callee's own state.
    pub scripts: Shared<BTreeMap<String, Arc<Vec<Op>>>>,
    pub globals: Globals,
    pub regs: [i64; 128],
    pub strings: Vec<String>,
    pub positions: [Pos; 128],
    pub slots: Slots,
    /// V09 recorded state (screen/UI, players, multiplayer/server/team,
    /// options, geometry/time, sound, graphics, spawn/battle, encounters,
    /// economy helpers); defaults and semantics are documented on its fields.
    pub v09: V09State,
    pub agents: Vec<i64>,
    pub parties: Vec<i64>,
    pub troop_names: Shared<BTreeMap<i64, String>>,
    pub party_names: Shared<BTreeMap<i64, String>>,
    pub agent_names: Shared<BTreeMap<i64, String>>,
    pub faction_names: Shared<BTreeMap<i64, String>>,
    /// V07 faction record state: colors written by `faction_set_color` /
    /// seeded and read by `faction_get_color`, and note visibility written by
    /// `faction_set_note_available`. Unseen ids read 0 / false.
    pub faction_colors: Shared<BTreeMap<i64, i64>>,
    pub faction_note_available: Shared<BTreeMap<i64, bool>>,
    /// Quest note visibility written by `quest_set_note_available`; an unseen
    /// quest reads false.
    pub quest_note_available: Shared<BTreeMap<i64, bool>>,
    /// Host-seeded display names for the `str_store_*_name` family
    /// (items, quests, info pages, classes, plurals); an unseeded id reads
    /// empty, like `troop_names`.
    pub item_names: Shared<BTreeMap<i64, String>>,
    pub item_name_plurals: Shared<BTreeMap<i64, String>>,
    pub troop_name_plurals: Shared<BTreeMap<i64, String>>,
    pub quest_names: Shared<BTreeMap<i64, String>>,
    pub info_page_names: Shared<BTreeMap<i64, String>>,
    pub class_names: Shared<BTreeMap<i64, String>>,
    /// Pairwise faction relations as written by `set_relation`, keyed by the
    /// ordered pair it was given. The sim records the pair literally; whether
    /// the engine also mirrors a write into the reverse pair is not evidenced
    /// in the repo docs/kit-meta, so a reverse read reads 0 here (see the
    /// W7-15 report) rather than the mirrored value.
    pub relations: Shared<BTreeMap<(i64, i64), i64>>,
    /// Each troop's faction as written by `troop_set_faction`; an unseen troop
    /// reads 0, like an unseen slot.
    pub troop_factions: Shared<BTreeMap<i64, i64>>,
    /// Each troop's level as seeded (`store_character_level`); an unseen troop
    /// reads 0, like an unseen slot.
    pub troop_levels: Shared<BTreeMap<i64, i64>>,
    /// Each troop's gold purse as seeded / written by the gold ops
    /// (`player_set_gold`, `troop_add_gold`, `troop_remove_gold`); an unseen
    /// troop reads 0, like an unseen slot.
    pub troop_gold: Shared<BTreeMap<i64, i64>>,
    /// Troops the host marks as heroes (`troop_is_hero`); the sim has no troop
    /// record table, so an unmarked troop is not a hero here.
    pub hero_troops: Shared<BTreeSet<i64>>,
    /// Quests the host marks active / succeeded (`check_quest_active` /
    /// `check_quest_succeeded`); an unmarked quest reads as neither.
    pub quest_active: Shared<BTreeSet<i64>>,
    pub quest_succeeded: Shared<BTreeSet<i64>>,
    /// Quests the host marks failed (`check_quest_failed`), like the active /
    /// succeeded sets above; an unmarked quest reads as not failed.
    pub quest_failed: Shared<BTreeSet<i64>>,
    /// Quests the host marks concluded (`check_quest_concluded`); an unmarked
    /// quest reads as not concluded. `succeed_quest` / `fail_quest` also
    /// conclude (`header_operations.py:551-552`, "#also concludes the quest").
    pub quest_concluded: Shared<BTreeSet<i64>>,
    /// Progression per quest as written by `set_quest_progression`; an unseen
    /// quest reads 0. There is no getter op for it in the kit, so this map is
    /// the only reading of a write.
    pub quest_progression: Shared<BTreeMap<i64, i64>>,
    /// Host-seeded (or `party_set_position`-written) position of each party,
    /// handed to a position register by `party_get_position`; an unseen party
    /// hands over the zero position, like `agent_positions`.
    pub party_positions: Shared<BTreeMap<i64, Pos>>,
    /// Each party's recorded map-AI dispatch state (see [`PartyAi`]); an
    /// unseen party reads the default (hold, no target, zero position).
    pub party_ai: Shared<BTreeMap<i64, PartyAi>>,
    /// Host-seeded position of each agent, handed to a position register by
    /// `agent_get_position`; an unseen agent hands over the zero position.
    pub agent_positions: Shared<BTreeMap<i64, Pos>>,
    /// Occupied items each troop carries, in slot order: `(item_id, modifier)`,
    /// kept in sync from the inventories in [`Vm::troop_states`] (V03). Reading
    /// this map is a convenience mirror; `troop_get_inventory_slot` and the
    /// other inventory ops read `troop_states`.
    pub troop_items: Shared<BTreeMap<i64, Vec<(i64, i64)>>>,
    /// Recorded troop state (V03 `troop_*` property and inventory ops); an
    /// unseen troop reads [`TroopState::default`].
    pub troop_states: Shared<BTreeMap<i64, Shared<TroopState>>>,
    /// Upgrade tree keyed by `(troop_id, upgrade_path)`; a missing node reads -1.
    pub troop_upgrades: Shared<BTreeMap<(i64, i64), i64>>,
    /// Item values read by `item_get_value` and multiplied into the `reg0`
    /// cost of `troop_remove_items`.
    pub item_values: Shared<BTreeMap<i64, i64>>,
    /// V06 item-record state: `item_flags` (itp_* properties + low-byte
    /// type), `item_capabilities` (itcf_* bits), `item_modifier_bits`
    /// (imodbit_* mask), `sold_in` faction lists and unpacked
    /// [`ItemStats`]; every map is host-seeded and an unseen item reads
    /// zero / empty ([`ItemStats::default`]).
    pub item_flags: Shared<BTreeMap<i64, i64>>,
    pub item_capabilities: Shared<BTreeMap<i64, i64>>,
    pub item_modifier_bits: Shared<BTreeMap<i64, i64>>,
    pub item_factions: Shared<BTreeMap<i64, Vec<i64>>>,
    pub item_stats: Shared<BTreeMap<i64, ItemStats>>,
    /// Current player profile face keys (`[0]` first, `[1]` second) copied by
    /// `troop_set_face_key_from_current_profile`.
    pub profile_face_keys: [String; 2],
    /// V05 text state: multiplayer usernames / face keys, server strings and
    /// the recorded text/message dispatches (see each field's doc below).
    pub player_usernames: Shared<BTreeMap<i64, String>>,
    pub player_face_keys: Shared<BTreeMap<i64, [String; 2]>>,
    pub server_name: String,
    pub server_password: String,
    pub welcome_message: String,
    /// Clickable-name stores (`str_store_*_name_link`) in call order; the
    /// register receives the plain display name (guess: link markup is
    /// engine-owned and not evidenced in the kit).
    pub string_links: Vec<NameLinkRecord>,
    /// `dialog_box` / `tutorial_box` calls in call order (recorded dispatch).
    pub dialog_boxes: Vec<DialogBoxRecord>,
    /// `question_box` calls in call order (recorded dispatch).
    pub question_boxes: Vec<QuestionBoxRecord>,
    /// `display_debug_message` lines `(text, colour)` in call order, kept
    /// apart from the on-screen `messages` and the log window `log_messages`.
    pub debug_messages: Vec<(String, i64)>,
    /// `set_show_messages` toggle (default true: window messages enabled).
    pub show_messages: bool,
    /// Last `set_tooltip_text` text (`None` until set).
    pub tooltip_text: Option<String>,
    /// `send_message_to_url` dispatches `(url_text, encode_url)` in call order;
    /// the sim makes no network request.
    pub url_requests: Vec<(String, bool)>,
    /// V05 tutorial-message state: the shown message (`None` = hidden, set by
    /// `tutorial_message` with string_id -1) and the box settings the
    /// `tutorial_message_set_*` ops record (defaults: no background, not
    /// centered, zero position/size — the kit only states the background
    /// default; the rest are recorded literals, guess).
    pub tutorial_message: Option<TutorialMessageState>,
    pub tutorial_message_background: bool,
    pub tutorial_message_center_justify: bool,
    pub tutorial_message_position: (i64, i64),
    pub tutorial_message_size: (i64, i64),
    /// V05 talk-info state: `talk_info_show` visibility (default hidden),
    /// `talk_info_set_relation_bar` value (`None` = bar hidden; only -100..=100
    /// shows it) and `talk_info_set_line` lines keyed by line number.
    pub talk_info_visible: bool,
    pub talk_info_relation_bar: Option<i64>,
    pub talk_info_lines: Shared<BTreeMap<i64, String>>,
    /// `troop_add_merchandise` dispatches `(troop, item_type, value)` in call
    /// order (item type/probability tables are host data the sim does not carry).
    pub troop_merchandise_adds: Vec<(i64, i64, i64)>,
    /// `troop_add_merchandise_with_faction` dispatches
    /// `(troop, faction, item_type, value)` in call order.
    pub troop_merchandise_faction_adds: Vec<(i64, i64, i64, i64)>,
    /// `troop_equip_items` dispatches (troop id) in call order; auto-equip
    /// choices need item type data the sim does not carry.
    pub troop_equip_calls: Vec<i64>,
    /// `troop_join` / `troop_join_as_prisoner` dispatches `(troop, as_prisoner)`
    /// in call order (the target p_main_party roster is also updated).
    pub troop_join_calls: Vec<(i64, bool)>,
    /// `troop_loot_troop` dispatches `(target, source, probability)` in call order.
    pub troop_loot_calls: Vec<(i64, i64, i64)>,
    /// `troop_sort_inventory` dispatches (troop id) in call order.
    pub troop_sort_calls: Vec<i64>,
    /// `troop_ensure_inventory_space` dispatches `(troop, value)` in call order.
    pub troop_ensure_inventory_space_calls: Vec<(i64, i64)>,
    /// Recorded member roster stacks per party (see [`PartyStack`]), in
    /// stack order; an unseen party reads as an empty roster.
    pub party_member_stacks: Shared<BTreeMap<i64, Vec<PartyStack>>>,
    /// Recorded prisoner roster stacks per party (see [`PartyStack`]).
    pub party_prisoner_stacks: Shared<BTreeMap<i64, Vec<PartyStack>>>,
    /// Recorded leader troop per party (`party_add_leader`); the kit has
    /// no getter op for it, so this is observable state only.
    pub party_leaders: Shared<BTreeMap<i64, i64>>,
    /// Recorded campaign state per party (see [`PartyState`]); an unseen
    /// party reads [`PartyState::default`].
    pub party_states: Shared<BTreeMap<i64, Shared<PartyState>>>,
    /// Attachment links child party -> host party (an unattached party reads
    /// -1 from `party_get_attached_to`).
    pub party_attached_to: Shared<BTreeMap<i64, i64>>,
    /// Host party -> directly attached child parties in attach order; this is
    /// what `party_get_num_attached_parties` and
    /// `party_get_attached_party_with_rank` read.
    pub party_attachments: Shared<BTreeMap<i64, Vec<i64>>>,
    /// No-arg `party_join` / `party_join_as_prisoner` dispatches in call
    /// order (false = `party_join`, true = `party_join_as_prisoner`); the ops
    /// act on an engine encounter context the sim has no state for, so the
    /// dispatch is recorded without changing any party.
    pub party_join_calls: Vec<bool>,
    /// `party_add_template` dispatches `(party, template, reverse_prisoner_status)`
    /// in call order (template composition tables are host data the sim does
    /// not carry, so the roster is not synthesized).
    pub party_template_adds: Vec<(i64, i64, i64)>,
    /// `party_relocate_near_party` dispatches `(party, target, radius)` in
    /// call order (the party's recorded position is moved to the target's).
    pub party_relocate_calls: Vec<(i64, i64, i64)>,
    /// `party_upgrade_with_xp` dispatches `(party, xp_amount, upgrade_path)`
    /// in call order; troop upgrade paths are not modeled by the sim.
    pub party_upgrade_calls: Vec<(i64, i64, i64)>,
    /// Deterministic RNG stream state (see `next_rand_u64`);
    /// seeded via [`Seed`], never from the system clock.
    pub rng_state: u64,
    pub named_ids: Shared<BTreeMap<String, i64>>,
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
    /// V07 scene state: `scene_set_day_time` hour (default 0, guess), `sf_*`
    /// flags per scene id (host-seeded; an unseeded scene reads 0),
    /// static/scene-spawned item placements per item id (host-seeded) and the
    /// `(item_id, instance_no)` -> prop-handle maps minted from them.
    pub scene_day_time: i64,
    pub scene_flags: Shared<BTreeMap<i64, i64>>,
    pub scene_item_positions: Shared<BTreeMap<i64, Vec<Pos>>>,
    pub scene_item_handles: Shared<BTreeMap<(i64, i64), i64>>,
    pub scene_spawned_item_positions: Shared<BTreeMap<i64, Vec<Pos>>>,
    pub scene_spawned_item_handles: Shared<BTreeMap<(i64, i64), i64>>,
    /// Visitor seated per scene entry: entry number -> `(troop_id, dna)`.
    pub visitors: Shared<BTreeMap<i64, (i64, String)>>,
    /// The presentation slot: `start_presentation` /
    /// `start_background_presentation` opens it, `presentation_set_duration 0`
    /// (or elapsed duration in [`Vm::presentation_frame`]) closes it back to
    /// `None`. The engine shows one presentation at a time (KNOWLEDGE.md:106,
    /// Deney 1: the second start replaces the first).
    pub current_presentation: Option<i64>,
    /// Duration `presentation_set_duration` last gave the active presentation,
    /// in the kit's 1/100 s units (0 until set / after close).
    pub presentation_duration: i64,
    /// True when the active slot was opened by `start_background_presentation`
    /// (game-menus-only channel, `header_operations.py:364`; no Native use).
    /// Guess: background presentations share the single slot and show one at a
    /// time like foreground ones.
    pub presentation_background: bool,
    /// Milliseconds elapsed since the active presentation opened, advanced by
    /// [`Vm::presentation_frame`]; duration expiry compares it with
    /// `presentation_duration * 10` (1/100 s -> ms; expiry itself is a guess,
    /// the kit only documents the unit).
    pub presentation_elapsed_ms: i64,
    /// Host-registered presentation trigger bodies by presentation id (see
    /// [`PresentationTriggers`]); unregistered ids still open the slot but run
    /// no trigger body.
    pub presentations: Shared<BTreeMap<i64, PresentationTriggers>>,
    /// Bridge metadata (name, flags, mesh) of presentations loaded through
    /// [`Vm::load_presentations`], keyed by the same id as
    /// [`Vm::presentations`] and [`Vm::current_presentation`].
    pub presentation_infos: Shared<BTreeMap<i64, PresentationInfo>>,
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
    /// Recorded agent state (V04 `agent_*` ops); an unseen agent reads
    /// [`AgentState::default`] (see [`Vm::agent_state`]).
    pub agent_states: Shared<BTreeMap<i64, AgentState>>,
    /// `itp_type_*` item type per item id (host-seeded; `agent_equip_item`).
    pub item_types: Shared<BTreeMap<i64, i64>>,
    /// V04 mission state (recorded dispatch only): talk toggle, duel mode,
    /// all-agents-spawned truth, time speed (`None` = 1x, i.e. the current
    /// `fixed_point_multiplier`), its pending move-to record, camera position,
    /// aperture and its animations, screen colour and its animation, camera
    /// target agent and rotation flag, camera animation id, template-entry
    /// overrides and the monotonic mission clock offers expire against.
    pub mission_talk_enabled: bool,
    pub mission_duel_mode: bool,
    pub mission_all_agents_spawned: bool,
    pub mission_time_speed_fp: Option<i64>,
    pub mission_time_speed_move: Option<(i64, i64)>,
    pub mission_cam_position: Pos,
    pub mission_cam_aperture: i64,
    pub mission_cam_animate_aperture: Option<(i64, i64, i64)>,
    /// `mission_cam_animate_to_position_and_aperture` record:
    /// `(snapshot, register_no, aperture, duration_ms, linearity)`.
    pub mission_cam_animate_position_and_aperture: Option<(Pos, i64, i64, i64, i64)>,
    pub mission_cam_screen_color: i64,
    pub mission_cam_animate_screen_color: Option<(i64, i64)>,
    pub mission_cam_target_agent: i64,
    pub mission_cam_target_agent_use_rotation: bool,
    pub mission_cam_animation: i64,
    /// `mission_tpl_entry_*` overrides keyed by `(mission_template_id, entry_no)`.
    pub mission_template_entries: Shared<BTreeMap<(i64, i64), MissionTemplateEntry>>,
    /// Monotonic mission clock in milliseconds, advanced by [`Vm::advance_mission_ms`]
    /// (never reset by `reset_mission_timer_*`); offer timeouts expire against it.
    pub mission_clock_ms: i64,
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
    pub overlays: Shared<BTreeMap<i64, Overlay>>,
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
    pub note_tableau_meshes: Shared<BTreeMap<(String, i64), i64>>,
    /// Scene-prop instances by sim-assigned handle (see [`PropInstance`]);
    /// handles mint sequentially from 1 via `scene_prop_get_instance`.
    pub prop_instances: Shared<BTreeMap<i64, PropInstance>>,
    /// `(scene_prop_kind, instance_no)` -> handle lookup.
    pub prop_instance_handles: Shared<BTreeMap<(i64, i64), i64>>,
    /// Next prop-instance handle to mint (starts at 1).
    pub next_prop_instance_id: i64,
    pub step_limit: usize,
    pub call_depth_limit: usize,
    /// Worked out once for each script.
    pub(crate) ready: ready::Scripts,
    pub steps: usize,
}

impl Default for Vm {
    fn default() -> Self {
        Self::new()
    }
}

thread_local! {
    static ON_BIG_STACK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `f` on a thread with a stack large enough for any chain of scripts, so that the many runs inside it need no
/// thread of their own.
pub fn with_big_stack<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    run_on_big_stack(move || {
        ON_BIG_STACK.set(true);
        f()
    })
}

/// Runs `f` on a scoped worker thread with a 16 MiB stack, so a deep real-mod
/// call chain never overflows the caller's thread stack (the Windows main
/// thread defaults to 1 MiB). A panic inside `f` propagates unchanged.
fn run_on_big_stack<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    if ON_BIG_STACK.get() {
        return f();
    }
    let cell = std::sync::Arc::new(std::sync::Mutex::new(Some(f)));
    let worker = {
        let cell = std::sync::Arc::clone(&cell);
        move || {
            let f = cell
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .take()
                .expect("the big-stack closure runs once");
            f()
        }
    };
    std::thread::scope(|scope| {
        match std::thread::Builder::new()
            .stack_size(16 << 20)
            .spawn_scoped(scope, worker)
        {
            Ok(handle) => handle.join().unwrap_or_else(|payload| std::panic::resume_unwind(payload)),
            Err(_) => {
                let f = cell
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .take()
                    .expect("a failed spawn never ran the closure");
                f()
            }
        }
    })
}

impl Vm {
    pub fn new() -> Self {
        let mut named_ids = BTreeMap::new();
        named_ids.insert("trp_player".to_owned(), 0);
        named_ids.insert("p_main_party".to_owned(), 0);
        Self {
            host: None,
            scripts: Shared::default(),
            globals: Globals::default(),
            regs: [0; 128],
            strings: vec![String::new(); 128],
            positions: [Pos::default(); 128],
            slots: Slots::default(),
            v09: V09State::new(),
            agents: Vec::new(),
            parties: Vec::new(),
            troop_names: Shared::default(),
            party_names: Shared::default(),
            agent_names: Shared::default(),
            faction_names: Shared::default(),
            faction_colors: Shared::default(),
            faction_note_available: Shared::default(),
            quest_note_available: Shared::default(),
            item_names: Shared::default(),
            item_name_plurals: Shared::default(),
            troop_name_plurals: Shared::default(),
            quest_names: Shared::default(),
            info_page_names: Shared::default(),
            class_names: Shared::default(),
            relations: Shared::default(),
            troop_factions: Shared::default(),
            troop_levels: Shared::default(),
            troop_gold: Shared::default(),
            hero_troops: Shared::default(),
            quest_active: Shared::default(),
            quest_succeeded: Shared::default(),
            quest_failed: Shared::default(),
            quest_concluded: Shared::default(),
            quest_progression: Shared::default(),
            party_positions: Shared::default(),
            party_ai: Shared::default(),
            agent_positions: Shared::default(),
            troop_items: Shared::default(),
            troop_states: Shared::default(),
            troop_upgrades: Shared::default(),
            item_values: Shared::default(),
            item_flags: Shared::default(),
            item_capabilities: Shared::default(),
            item_modifier_bits: Shared::default(),
            item_factions: Shared::default(),
            item_stats: Shared::default(),
            profile_face_keys: [String::new(), String::new()],
            player_usernames: Shared::default(),
            player_face_keys: Shared::default(),
            server_name: String::new(),
            server_password: String::new(),
            welcome_message: String::new(),
            string_links: Vec::new(),
            dialog_boxes: Vec::new(),
            question_boxes: Vec::new(),
            debug_messages: Vec::new(),
            show_messages: true,
            tooltip_text: None,
            url_requests: Vec::new(),
            tutorial_message: None,
            tutorial_message_background: false,
            tutorial_message_center_justify: false,
            tutorial_message_position: (0, 0),
            tutorial_message_size: (0, 0),
            talk_info_visible: false,
            talk_info_relation_bar: None,
            talk_info_lines: Shared::default(),
            troop_merchandise_adds: Vec::new(),
            troop_merchandise_faction_adds: Vec::new(),
            troop_equip_calls: Vec::new(),
            troop_join_calls: Vec::new(),
            troop_loot_calls: Vec::new(),
            troop_sort_calls: Vec::new(),
            troop_ensure_inventory_space_calls: Vec::new(),
            named_ids: named_ids.into(),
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
            scene_day_time: 0,
            scene_flags: Shared::default(),
            scene_item_positions: Shared::default(),
            scene_item_handles: Shared::default(),
            scene_spawned_item_positions: Shared::default(),
            scene_spawned_item_handles: Shared::default(),
            visitors: Shared::default(),
            current_presentation: None,
            presentation_duration: 0,
            presentation_background: false,
            presentation_elapsed_ms: 0,
            presentations: Shared::default(),
            presentation_infos: Shared::default(),
            mission_cam_mode: 0,
            mission_cam_mode_duration: 0,
            mission_cam_mode_value: 0,
            mission_cam_target_position: Pos::default(),
            mission_cam_target_register: 0,
            mission_cam_animate_duration: 0,
            mission_cam_animate_value: 0,
            agent_states: Shared::default(),
            item_types: Shared::default(),
            mission_talk_enabled: false,
            mission_duel_mode: false,
            mission_all_agents_spawned: false,
            mission_time_speed_fp: None,
            mission_time_speed_move: None,
            mission_cam_position: Pos::default(),
            mission_cam_aperture: 0,
            mission_cam_animate_aperture: None,
            mission_cam_animate_position_and_aperture: None,
            mission_cam_screen_color: 0,
            mission_cam_animate_screen_color: None,
            mission_cam_target_agent: -1,
            mission_cam_target_agent_use_rotation: false,
            mission_cam_animation: 0,
            mission_template_entries: Shared::default(),
            mission_clock_ms: 0,
            current_menu: None,
            screen_returned: false,
            menu_tableau_material: 0,
            menu_tableau_value: 0,
            menu_tableau_position: Pos::default(),
            menu_tableau_position_register: 0,
            overlays: Shared::default(),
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
            note_tableau_meshes: Shared::default(),
            prop_instances: Shared::default(),
            prop_instance_handles: Shared::default(),
            next_prop_instance_id: 1,
            step_limit: 200_000,
            call_depth_limit: 64,
            ready: ready::Scripts::default(),
            steps: 0,
            party_member_stacks: Shared::default(),
            party_prisoner_stacks: Shared::default(),
            party_leaders: Shared::default(),
            party_states: Shared::default(),
            party_attached_to: Shared::default(),
            party_attachments: Shared::default(),
            party_join_calls: Vec::new(),
            party_template_adds: Vec::new(),
            party_relocate_calls: Vec::new(),
            party_upgrade_calls: Vec::new(),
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
        self.faction_colors.extend(seed.faction_colors);
        self.faction_note_available.extend(seed.faction_note_available);
        self.quest_note_available.extend(seed.quest_note_available);
        if let Some(hour) = seed.scene_day_time {
            self.scene_day_time = hour;
        }
        self.scene_flags.extend(seed.scene_flags);
        for (item, positions) in seed.scene_item_positions {
            let mut kept = Vec::with_capacity(positions.len());
            for (idx, pos) in positions.into_iter().enumerate() {
                let handle = self.next_prop_instance_id;
                self.next_prop_instance_id = self.next_prop_instance_id.wrapping_add(1);
                let instance_no = idx as i64;
                self.scene_item_handles.insert((item, instance_no), handle);
                self.prop_instances.insert(
                    handle,
                    PropInstance {
                        origin: PropOrigin::SceneItem,
                        kind: item,
                        instance_no,
                        position: pos,
                        starting_position: pos,
                        ..Default::default()
                    },
                );
                kept.push(pos);
            }
            self.scene_item_positions.insert(item, kept);
        }
        for (item, positions) in seed.scene_spawned_item_positions {
            let mut kept = Vec::with_capacity(positions.len());
            for (idx, pos) in positions.into_iter().enumerate() {
                let handle = self.next_prop_instance_id;
                self.next_prop_instance_id = self.next_prop_instance_id.wrapping_add(1);
                let instance_no = idx as i64;
                self.scene_spawned_item_handles.insert((item, instance_no), handle);
                self.prop_instances.insert(
                    handle,
                    PropInstance {
                        origin: PropOrigin::SpawnedItem,
                        kind: item,
                        instance_no,
                        position: pos,
                        starting_position: pos,
                        ..Default::default()
                    },
                );
                kept.push(pos);
            }
            self.scene_spawned_item_positions.insert(item, kept);
        }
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
        self.party_states.extend(seed.party_states.into_iter().map(|(party, state)| (party, state.into())));
        for (child, host) in seed.party_attachments {
            self.attach_party(child, host);
        }
        self.troop_states.extend(seed.troop_states.into_iter().map(|(troop, state)| (troop, state.into())));
        let seeded_troops: Vec<i64> = self
            .troop_states
            .iter()
            .filter(|(_, st)| st.inventory.values().any(|slot| slot.item >= 0))
            .map(|(troop, _)| *troop)
            .collect();
        for troop in seeded_troops {
            self.sync_troop_items(troop);
        }
        self.troop_upgrades.extend(seed.troop_upgrades);
        self.item_values.extend(seed.item_values);
        self.item_flags.extend(seed.item_flags);
        self.item_capabilities.extend(seed.item_capabilities);
        self.item_modifier_bits.extend(seed.item_modifier_bits);
        self.item_factions.extend(seed.item_factions);
        self.item_stats.extend(seed.item_stats);
        if let Some(keys) = seed.profile_face_keys {
            self.profile_face_keys = keys;
        }
        if let Some(seed) = seed.rng_seed {
            self.rng_state = (seed as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
        }
        self.agent_states.extend(seed.agent_states);
        self.item_types.extend(seed.item_types);
        if seed.mission_all_agents_spawned {
            self.mission_all_agents_spawned = true;
        }
        self.player_usernames.extend(seed.player_usernames);
        self.player_face_keys.extend(seed.player_face_keys);
        if let Some(name) = seed.server_name {
            self.server_name = name;
        }
        if let Some(password) = seed.server_password {
            self.server_password = password;
        }
        if let Some(text) = seed.welcome_message {
            self.welcome_message = text;
        }
    }

    /// The face-key string `str_store_player_face_keys` hands out for
    /// `player`: the seeded `player_face_keys` entry when present, else player
    /// 0 (the single-player player) falls back to `profile_face_keys[0]`;
    /// other/unseeded players read empty.
    pub fn player_face_key(&self, player: i64) -> &str {
        if let Some(keys) = self.player_face_keys.get(&player) {
            keys[0].as_str()
        } else if player == 0 {
            self.profile_face_keys[0].as_str()
        } else {
            ""
        }
    }

    /// Next deterministic random output (Knuth MMIX LCG, high bits): the
    /// sim's answer to the engine's unseeded stream — same seed, same
    /// sequence, every run. Engine-stream parity is NOT claimed.
    pub fn next_rand_u64(&mut self) -> u64 {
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
        self.scripts.insert(bare, Arc::new(ops));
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

    /// Reads a troop's recorded state, or [`TroopState::default`] for an
    /// unseen troop (scalars 0, health 100, capacity 106, empty inventory).
    /// Reading creates no entry.
    pub fn troop_state(&self, troop: i64) -> TroopState {
        self.troop_ref(troop).clone()
    }

    /// [`Vm::troop_state`] without a copy.
    pub(crate) fn troop_ref(&self, troop: i64) -> &TroopState {
        static UNSEEN: std::sync::LazyLock<TroopState> = std::sync::LazyLock::new(TroopState::default);
        self.troop_states.get(&troop).map_or_else(|| &*UNSEEN, |state| state)
    }

    /// Mutable recorded state for `troop`, creating a default entry on first
    /// write.
    pub fn troop_state_mut(&mut self, troop: i64) -> &mut TroopState {
        self.troop_states.entry(troop).or_default()
    }

    /// Reads a party's recorded campaign state, or [`PartyState::default`]
    /// for an unseen party (all zeros, helpfulness 100, cur_town/battle
    /// opponent -1). Reading creates no entry.
    pub fn party_state(&self, party: i64) -> PartyState {
        self.party_ref(party).clone()
    }

    /// [`Vm::party_state`] without a copy.
    pub(crate) fn party_ref(&self, party: i64) -> &PartyState {
        static UNSEEN: std::sync::LazyLock<PartyState> = std::sync::LazyLock::new(PartyState::default);
        self.party_states.get(&party).map_or_else(|| &*UNSEEN, |state| state)
    }

    /// Whether `party` is on the map now.
    pub(crate) fn party_is_there(&self, party: i64) -> bool {
        crate::watch::holds(&self.parties, party)
    }

    /// Mutable recorded state for `party`, creating a default entry on first
    /// write.
    pub fn party_state_mut(&mut self, party: i64) -> &mut PartyState {
        self.party_states.entry(party).or_default()
    }

    /// Records `child` attached to `host` (re-attaching moves it out of any
    /// previous host's list first, so a party is never listed under two
    /// hosts or twice under one).
    pub fn attach_party(&mut self, child: i64, host: i64) {
        self.detach_party(child);
        self.party_attached_to.insert(child, host);
        let list = self.party_attachments.entry(host).or_default();
        if !list.contains(&child) {
            list.push(child);
        }
    }

    /// Removes `child`'s attachment link, if any; leaves the previous host's
    /// list empty (absent) when it had no other attached parties.
    pub fn detach_party(&mut self, child: i64) {
        if let Some(old_host) = self.party_attached_to.remove(&child) {
            let now_empty = match self.party_attachments.get_mut(&old_host) {
                Some(list) => {
                    list.retain(|&c| c != child);
                    list.is_empty()
                }
                None => false,
            };
            if now_empty {
                self.party_attachments.remove(&old_host);
            }
        }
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
        self.mission_clock_ms = self.mission_clock_ms.wrapping_add(ms);
    }

    /// Reads an agent's recorded state, or [`AgentState::default`] for an
    /// unseen agent. Reading creates no entry.
    pub fn agent_state(&self, agent: i64) -> AgentState {
        self.agent_states.get(&agent).cloned().unwrap_or_default()
    }

    /// Mutable recorded state for `agent`, creating a default entry on first
    /// write.
    pub fn agent_state_mut(&mut self, agent: i64) -> &mut AgentState {
        self.agent_states.entry(agent).or_default()
    }

    /// The mission-template override record for `(template, entry)`, or the
    /// default (no flags, no items) when the entry was never touched.
    pub fn mission_template_entry(&self, template: i64, entry: i64) -> MissionTemplateEntry {
        self.mission_template_entries
            .get(&(template, entry))
            .cloned()
            .unwrap_or_default()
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
        // Debug builds of the giant interpreter frame use more than the Windows
        // main thread's 1 MiB stack once real mod call chains nest a few deep, so
        // every top-level entry runs on a large reserved stack (like the compiler's
        // own lowering walk). The OS commits only pages actually touched.
        let vm = self;
        run_on_big_stack(move || vm.exec_frame(ops, &[], 0))
    }

    /// [`Vm::run_ops`] for a block that runs again and again: it is made ready only the first time.
    pub fn run_block(&mut self, ops: &Arc<Vec<Op>>) -> Result<bool, SimError> {
        let vm = self;
        run_on_big_stack(move || vm.exec_script(ops, &[], 0))
    }

    /// Calls a registered script by name (`"foo"` or `"script_foo"`) with script parameters.
    pub fn call(&mut self, script: &str, params: &[i64]) -> Result<bool, SimError> {
        let bare = script.strip_prefix("script_").unwrap_or(script);
        // Exact key first: `add_script` stores the bare name, but a host that put a
        // script directly into `scripts` under a `script_`-prefixed key can still
        // call it by that key; otherwise the usual `script_` prefix is stripped.
        let ops = self
            .scripts
            .get(script)
            .or_else(|| self.scripts.get(bare))
            .cloned()
            .ok_or_else(|| SimError::UnknownScript(script.to_owned()))?;
        let vm = self;
        run_on_big_stack(move || vm.exec_script(&ops, params, 0))
    }

    /// Read API: the live overlay record for `id`, or `None` when the id was
    /// never minted or its presentation has closed.
    pub fn overlay(&self, id: i64) -> Option<&Overlay> {
        self.overlays.get(&id)
    }

    /// Read API: every live overlay in paint order (ascending `layer`).
    pub fn overlays_in_layer_order(&self) -> Vec<&Overlay> {
        let mut list: Vec<&Overlay> = self.overlays.values().collect();
        list.sort_by_key(|o| o.layer);
        list
    }

    /// Read API: the overlays that are currently shown (`display`), in paint
    /// order.
    pub fn visible_overlays(&self) -> Vec<&Overlay> {
        self.overlays_in_layer_order().into_iter().filter(|o| o.display).collect()
    }

    /// Read API: live overlays minted while `presentation_id` was active, in
    /// paint order.
    pub fn presentation_overlays(&self, presentation_id: i64) -> Vec<&Overlay> {
        self.overlays_in_layer_order()
            .into_iter()
            .filter(|o| o.presentation == Some(presentation_id))
            .collect()
    }

    /// Read API: whether `presentation_id` owns the active presentation slot.
    pub fn is_presentation_active(&self, presentation_id: i64) -> bool {
        self.current_presentation == Some(presentation_id)
    }

    /// Host API: register the five trigger bodies of a presentation (a
    /// lowered `screen`); see [`PresentationTriggers`].
    pub fn register_presentation(&mut self, id: i64, triggers: PresentationTriggers) {
        self.presentations.insert(id, triggers);
    }

    /// Closes the active presentation, destroying the overlays it owns and
    /// resetting the container pointer and duration. Retired overlay ids are
    /// never reused.
    pub fn close_presentation(&mut self) {
        let Some(id) = self.current_presentation.take() else { return; };
        let removed: BTreeSet<i64> = self
            .overlays
            .iter()
            .filter(|(_, o)| o.presentation == Some(id))
            .map(|(overlay_id, _)| *overlay_id)
            .collect();
        self.overlays.retain(|_, o| o.presentation != Some(id));
        // Keep surviving unowned overlays consistent: a container that was
        // destroyed resets to -1 and focus never remains on a closed screen.
        for entry in self.overlays.values_mut() {
            if removed.contains(&entry.container) {
                entry.container = -1;
            }
            entry.focus = false;
        }
        self.container_overlay = -1;
        self.presentation_duration = 0;
        self.presentation_background = false;
        self.presentation_elapsed_ms = 0;
    }

    /// Opens `id` as the active presentation (closing the previous one) and
    /// runs its registered `on_load` trigger body with no parameters. Called
    /// by the `start_presentation` / `start_background_presentation` ops.
    pub(crate) fn open_presentation(
        &mut self,
        id: i64,
        background: bool,
        depth: usize,
    ) -> Result<(), SimError> {
        self.close_presentation();
        self.current_presentation = Some(id);
        self.presentation_background = background;
        self.presentation_duration = 0;
        self.presentation_elapsed_ms = 0;
        self.container_overlay = -1;
        self.trigger_params.clear();
        let ops = self.presentations.get(&id).map(|t| t.on_load.clone()).unwrap_or_default();
        if !ops.is_empty() {
            self.exec_frame(&ops, &[], depth + 1)?;
        }
        Ok(())
    }

    /// Host frame tick for the active presentation: advances its clock by
    /// `frame_ms`, runs `ti_on_presentation_run` with the elapsed milliseconds
    /// as `trigger_param_1` (`docs/bilgi/UI_ENVANTER.md` §2), and then closes
    /// the presentation when a non-zero duration has elapsed (`duration` is
    /// 1/100 s; auto-close timing is a guess). Does nothing without an active
    /// presentation; negative ticks are refused.
    pub fn presentation_frame(&mut self, frame_ms: i64) -> Result<(), SimError> {
        if frame_ms < 0 {
            return Err(SimError::InvalidValue {
                op: "presentation_frame".into(),
                arg: "frame_ms",
                value: frame_ms,
            });
        }
        let Some(id) = self.current_presentation else { return Ok(()); };
        self.presentation_elapsed_ms = self.presentation_elapsed_ms.saturating_add(frame_ms);
        let elapsed = self.presentation_elapsed_ms;
        self.trigger_params.clear();
        self.trigger_params.push(elapsed);
        let ops = self.presentations.get(&id).map(|t| t.on_run.clone()).unwrap_or_default();
        if !ops.is_empty() {
            self.exec_frame(&ops, &[], 0)?;
        }
        if self.current_presentation == Some(id) && self.presentation_duration > 0 {
            let due_ms = self.presentation_duration.saturating_mul(10);
            if self.presentation_elapsed_ms >= due_ms {
                self.close_presentation();
            }
        }
        Ok(())
    }

    /// Host event: runs `ti_on_presentation_event_state_change` with
    /// `trigger_param_1 = overlay_id`, `trigger_param_2 = value`; when `text`
    /// is given it becomes `s0` (text-box contents, `docs/bilgi/UI_ENVANTER.md`
    /// §2). Does nothing without an active presentation.
    pub fn presentation_event_state_change(
        &mut self,
        overlay_id: i64,
        value: i64,
        text: Option<&str>,
    ) -> Result<(), SimError> {
        let Some(id) = self.current_presentation else { return Ok(()); };
        self.trigger_params.clear();
        self.trigger_params.push(overlay_id);
        self.trigger_params.push(value);
        if let Some(text) = text {
            self.strings[0] = text.to_owned();
        }
        let ops = self
            .presentations
            .get(&id)
            .map(|t| t.on_event_state_change.clone())
            .unwrap_or_default();
        if !ops.is_empty() {
            self.exec_frame(&ops, &[], 0)?;
        }
        Ok(())
    }

    /// Host event: runs `ti_on_presentation_mouse_enter_leave` with
    /// `trigger_param_1 = overlay_id` and `trigger_param_2 = 0` on enter /
    /// `1` on leave (`header_triggers.py`, `docs/bilgi/UI_ENVANTER.md` §2).
    pub fn presentation_mouse_enter_leave(
        &mut self,
        overlay_id: i64,
        leaving: bool,
    ) -> Result<(), SimError> {
        let Some(id) = self.current_presentation else { return Ok(()); };
        self.trigger_params.clear();
        self.trigger_params.push(overlay_id);
        self.trigger_params.push(i64::from(leaving));
        let ops = self
            .presentations
            .get(&id)
            .map(|t| t.on_mouse_enter_leave.clone())
            .unwrap_or_default();
        if !ops.is_empty() {
            self.exec_frame(&ops, &[], 0)?;
        }
        Ok(())
    }

    /// Host event: runs `ti_on_presentation_mouse_press` with
    /// `trigger_param_1 = overlay_id` and `trigger_param_2 = button`
    /// (`0` left, `1` right, `2` middle, `header_triggers.py`); any other
    /// button is refused. Does nothing without an active presentation.
    pub fn presentation_mouse_press(
        &mut self,
        overlay_id: i64,
        button: i64,
    ) -> Result<(), SimError> {
        if !(0..=2).contains(&button) {
            return Err(SimError::InvalidValue {
                op: "ti_on_presentation_mouse_press".into(),
                arg: "button",
                value: button,
            });
        }
        let Some(id) = self.current_presentation else { return Ok(()); };
        self.trigger_params.clear();
        self.trigger_params.push(overlay_id);
        self.trigger_params.push(button);
        let ops = self
            .presentations
            .get(&id)
            .map(|t| t.on_mouse_press.clone())
            .unwrap_or_default();
        if !ops.is_empty() {
            self.exec_frame(&ops, &[], 0)?;
        }
        Ok(())
    }
}
