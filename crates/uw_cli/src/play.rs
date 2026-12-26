//! `uw play [folder]`: a project's own logic, played in the terminal without opening Warband.
//!
//! The final tables of the project (the same ones `uw build` writes) are loaded into [`uw_sim::Vm`],
//! `script_game_start` runs, and the player walks through menus, conversations and days with typed commands.
//! Nothing here knows a mechanic of any mod: only what the engine itself does with the tables.
//!
//! What the terminal cannot do is said, not hidden: 3D scenes are answered with `win` / `lose` / `leave` or played
//! through as the rough model of `fight.rs`, parties ride straight to where they were sent, but nobody chases or fights, and `problems` lists every operation the simulator does not carry out.
//!
//! Assumptions about the engine (the kit does not settle them):
//! - a simple trigger first fires one interval after the start; a trigger with interval 0 (every frame in the
//!   game) fires once per hour here;
//! - after a menu option that opens nothing, the same menu is shown again without running its opening block; when
//!   the option rests, the hours pass before that, unless something opens meanwhile;
//! - `start_map_conversation` begins in `event_triggered` from a trigger (module_dialogs.py) and in `start` from a menu.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;

use serde_json::Value as Json;
use uw_atlas::Atlas;
use uw_decomp::project::load::Place;
use uw_decomp::items;
use uw_sim::host::{takes_string, Host, PartyTemplate};
use uw_sim::{Arg, Op, PartyStack, Pos, SlotSpace, Vm};

pub mod balance;
mod blocks;
mod drawn;
mod fight;
mod map;
pub mod robot;
mod tour;

const USAGE: &str = "usage: uw play [folder] [--script <file>] [--seed <n>] [--strict] [--atlas <atlas.json>]";

const HELP: &str = "\
menus    menu <name>, camp, <number> or pick \"words of it\" picks an option, look shows it again
people   talk <troop or party> [from <state>], bye (inside a talk)
map      go <party> (at once), ride <party> (hour by hour, and others may catch you on the way),
         peace on|off (whether parties hunt their enemies), see <party> (a new party has no name: its number, or a global that holds it), wait <n> hours|days
scenes   win, lose, leave (when a scene or battle starts), or play it through as a rough model:
         fight [5 seconds] (you strike too), wait 5 seconds (you stand still), press f, hold left shift [2 seconds],
         release left shift, press tab, answer yes|no, hit enemy 40, hit player 30
screens  1 clicks what has that number, put 2 40 gives it a value, wait 3 seconds, leave (as the Escape key)
look     see gold | $global | <troop> | <party> | <faction> | <quest>, find <word>
change   set gold|$global <n>, run <script> [numbers or names], do <operation> [arguments]
test     expect <thing> <op> <value>   (= != < > <= >=)
         expect text \"...\", expect no text \"...\", expect option \"...\", expect menu = <name>
         things: gold, gold of X, $global, reg0, hours, day, relation A and B, troops X, item X,
         size of <party>, skill <name> of X, slot <n> of X, problems,
         quest X (0 not taken, 1 active, 2 succeeded, 3 failed);
         item X counts all of them you carry; menu can be a screen of the mod too
         in a scene: health of player (percent), hitpoints of X, speed of X, team of X, enemies, allies, kills,
         agents of <troop>, seconds; X is player, enemy, ally, a troop or an agent's number
         a line that begins with # is a note
other    problems, problems all, save, load, quit";

/// Warband's operation flags (header_operations.py: neg, this_or_next).
const NEG: u64 = 0x8000_0000;
const THIS_OR_NEXT: u64 = 0x4000_0000;
/// `ti_once` (header_triggers.py).
const ONCE: f64 = 100_000_000.0;
/// Dialog partner flags (header_dialogs.py).
const ANYONE: u64 = 0xfff;
const PLYR: u64 = 0x1_0000;
const PARTY_TPL: u64 = 0x2_0000;
/// Longest chain of menus or lines that open each other before play gives up.
const CHAIN: usize = 60;
/// Operations one block may run; the game has no limit, so this only catches endless loops.
const STEPS: usize = 60_000_000;

type Block = Arc<Vec<Op>>;

struct MenuOption {
    name: String,
    condition: Block,
    text: String,
    consequence: Block,
}

struct Menu {
    name: String,
    text: String,
    opening: Block,
    options: Vec<MenuOption>,
}

struct Line {
    partner: u64,
    state: String,
    condition: Block,
    text: String,
    to: String,
    consequence: Block,
}

struct Trigger {
    name: String,
    check: f64,
    delay: f64,
    rearm: f64,
    condition: Block,
    consequence: Block,
}

struct Mission {
    /// `mtf_*`
    flags: i64,
    entries: Vec<fight::Entry>,
    triggers: Vec<Trigger>,
}

/// Everything about the module that does not change while it is played.
struct World {
    atlas: Atlas,
    /// `trp_player` -> 0, over every table.
    ids: BTreeMap<String, i64>,
    /// Table -> ids in order, with their prefix.
    names: BTreeMap<String, Vec<String>>,
    /// Shown name of a record, by its full id.
    shown: BTreeMap<String, String>,
    menus: Vec<Menu>,
    lines: Vec<Line>,
    triggers: Vec<Trigger>,
    missions: Vec<Mission>,
    skills: Vec<String>,
    /// The mod's own variables: the name, the player's slot that keeps it, and whether it holds a thing (its number + 1).
    vars: Vec<(String, i64, bool)>,
}

#[derive(Clone)]
struct Clock {
    /// When a trigger is checked next; infinite once it is spent.
    next: f64,
    /// When its delayed consequences run.
    due: Option<f64>,
}

#[derive(Clone)]
enum Screen {
    Map,
    /// each option with what it said when the menu was shown: the next one may use the same words for its own
    Menu { id: usize, options: Vec<(usize, String)> },
    Talk { options: Vec<(usize, i64, String)>, menu: Option<usize> },
    Scene { mission: Option<usize>, menu: Option<usize> },
    /// a screen of the mod's own, and the menu it was opened from
    Drawn { parts: Vec<drawn::Part>, back: Option<usize> },
}

/// What the last printed state was, so only changes are said.
#[derive(Clone, Default)]
struct Seen {
    gold: i64,
    members: BTreeMap<i64, i64>,
    active: BTreeSet<i64>,
    succeeded: BTreeSet<i64>,
    failed: BTreeSet<i64>,
    boxes: usize,
    questions: usize,
    problems: usize,
}

#[derive(Clone)]
struct State {
    vm: Vm,
    clocks: Vec<Clock>,
    screen: Screen,
    seen: Seen,
    /// Hours a `rest_for_hours` still has to pass.
    rest: i64,
    /// The open menu as it was shown: showing it runs its conditions, which may change what it says.
    face: Rc<str>,
    /// The scene that is open, when it is played through and not only won or lost.
    fight: Option<fight::Fight>,
    road: map::Road,
}

struct Play {
    world: Rc<World>,
    now: State,
    saved: Option<State>,
    /// What was shown since the last command that did something; `expect text` reads it.
    heard: String,
    quiet: bool,
    /// Set by `--strict` at the first problem.
    stopped: Option<String>,
    /// What a robot wants to know of the way it went.
    log: Option<Log>,
    /// What the modder has to do with; without it everything is said.
    theirs: Option<Theirs>,
    /// The longest a rest may take: `wait here for some time` is a year.
    patience: i64,
}

/// Tells the faults of the modder's records from those the game has always had.
struct Theirs {
    records: BTreeSet<String>,
    /// record and message, as the game shows them without the mod
    old: BTreeSet<(String, String)>,
    /// the ways an operation without an effect here is run without the mod
    missed: BTreeSet<Vec<String>>,
}

/// What ran while somebody played, over every copy of the game.
#[derive(Default)]
struct Log {
    /// Record -> the most operations it ever took in one go.
    records: BTreeMap<String, usize>,
    /// The lines of talk that were said, by their place in the table.
    said: BTreeSet<usize>,
    /// Choices of menus that were made: `mnu_camp option rest`.
    picked: BTreeSet<String>,
    /// Triggers that ran to their end, scenes entered and screens shown.
    did: BTreeSet<String>,
    /// How much was done: operations run, and what other work is worth in them.
    work: u64,
}

fn text(value: Option<&Json>) -> String {
    value.and_then(Json::as_str).unwrap_or_default().to_owned()
}

/// A whole number of any size the kit writes, cut to the simulator's 64 bits.
fn int(value: Option<&Json>) -> i64 {
    big(value) as i64
}

/// The low 128 bits of a whole number: a troop's level stands below bits the kit sets above them.
fn big(value: Option<&Json>) -> u128 {
    match value {
        Some(Json::Number(n)) => match n.to_string().parse::<i128>() {
            Ok(n) => n as u128,
            Err(_) if n.to_string().bytes().all(|b| b.is_ascii_digit()) => {
                n.to_string().bytes().fold(0, |sum: u128, digit| sum.wrapping_mul(10).wrapping_add((digit - b'0').into()))
            }
            Err(_) => n.as_f64().unwrap_or(0.0) as i128 as u128,
        },
        _ => 0,
    }
}

/// The 4-bit fields of a decimal number longer than 128 bits (a troop's packed skills).
fn nibbles(value: Option<&Json>) -> Vec<i64> {
    let Some(Json::Number(n)) = value else { return Vec::new() };
    let mut digits: Vec<u32> = n.to_string().bytes().filter_map(|b| (b as char).to_digit(10)).collect();
    let mut out = Vec::new();
    while digits.iter().any(|d| *d != 0) && out.len() < 80 {
        let mut rest = 0;
        for digit in &mut digits {
            let whole = rest * 10 + *digit;
            *digit = whole / 16;
            rest = whole % 16;
        }
        out.push(rest as i64);
    }
    out
}

fn float(value: Option<&Json>) -> f64 {
    value.and_then(Json::as_f64).unwrap_or(0.0)
}

/// Turns the tables' records into the simulator's form.
struct Loader<'a> {
    ids: BTreeMap<String, i64>,
    ops: BTreeMap<u64, String>,
    constants: BTreeMap<&'a str, i64>,
    strings: BTreeMap<i64, String>,
    quick: BTreeMap<String, i64>,
    unknown: BTreeSet<String>,
}

impl<'a> Loader<'a> {
    fn new(atlas: &'a Atlas) -> Self {
        let known: BTreeSet<&str> = uw_sim::supported_ops().iter().copied().collect();
        let mut ops: BTreeMap<u64, String> = BTreeMap::new();
        for op in &atlas.ops {
            // several names can share a code: keep the one the simulator knows
            if !ops.contains_key(&op.code) || known.contains(op.name.as_str()) {
                ops.insert(op.code, op.name.clone());
            }
        }
        let constants = atlas.constants.iter().filter_map(|c| Some((c.name.as_str(), c.value.as_i64()?))).collect();
        Loader {
            ids: BTreeMap::new(),
            ops,
            constants,
            strings: BTreeMap::new(),
            quick: BTreeMap::new(),
            unknown: BTreeSet::new(),
        }
    }

    fn arg(&mut self, op: &str, index: usize, value: &Json) -> Arg {
        let string = takes_string(op, index);
        match value {
            Json::Number(_) => {
                let n = int(Some(value));
                // `reg0` is the number `opmask_register | 0` in the kit (header_common.py)
                if n > 0 && n >> 56 == 1 { Arg::Reg((n & 0x7f) as u8) } else { Arg::Int(n) }
            }
            Json::String(s) => self.name_arg(op, index, s, string),
            other => {
                // a one-element tuple or an expression the kit wrote as a list
                let inner = items(other).and_then(|list| list.first()).cloned();
                inner.map_or(Arg::Int(0), |inner| self.arg(op, index, &inner))
            }
        }
    }

    fn name_arg(&mut self, op: &str, index: usize, s: &str, string: bool) -> Arg {
        let numbered = |prefix: &str| s.strip_prefix(prefix).and_then(|n| n.parse::<u8>().ok()).filter(|n| *n < 128);
        if s.starts_with('$') {
            return Arg::Global(s.to_owned());
        }
        if s.starts_with(':') {
            return Arg::Local(s.to_owned());
        }
        if let Some(n) = numbered("reg") {
            return Arg::Reg(n);
        }
        if s.starts_with('@') {
            if string {
                return Arg::Text(s.to_owned());
            }
            let next = 1_000_000 + self.quick.len() as i64;
            let id = *self.quick.entry(s.to_owned()).or_insert(next);
            self.strings.insert(id, s.to_owned());
            return Arg::Int(id);
        }
        if op == "call_script" && index == 0 {
            return Arg::Name(s.to_owned());
        }
        if let Some(id) = self.ids.get(&identifier(s)) {
            return match self.strings.get(id) {
                Some(text) if string && s.starts_with("str_") => Arg::Text(text.clone()),
                _ => Arg::Int(*id),
            };
        }
        if let Some(n) = numbered("s") {
            return if string { Arg::Name(s.to_owned()) } else { Arg::Int(n.into()) };
        }
        if let Some(n) = numbered("pos") {
            return Arg::Int(n.into());
        }
        if let Some(value) = self.constants.get(s) {
            return Arg::Int(*value);
        }
        self.unknown.insert(s.to_owned());
        Arg::Name(s.to_owned())
    }

    fn op(&mut self, statement: &Json) -> Option<Op> {
        let (code, args) = match statement {
            Json::Number(n) => (n.as_u64()?, &[][..]),
            other => {
                let parts = items(other)?;
                (parts.first()?.as_u64()?, &parts[1..])
            }
        };
        let bare = code & !(NEG | THIS_OR_NEXT);
        let name = self.ops.get(&bare).cloned().unwrap_or_else(|| format!("operation {bare}"));
        let args = args.iter().enumerate().map(|(i, value)| self.arg(&name, i, value)).collect();
        Some(Op { name, args, neg: code & NEG != 0, this_or_next: code & THIS_OR_NEXT != 0 })
    }

    fn block(&mut self, value: Option<&Json>) -> Block {
        let statements = value.and_then(items).cloned().unwrap_or_default();
        Arc::new(statements.iter().filter_map(|statement| self.op(statement)).collect())
    }

    /// A reference inside a record: a number, or a name with or without its table's prefix.
    fn reference(&self, value: Option<&Json>, prefix: &str) -> i64 {
        match value {
            Some(Json::String(s)) => {
                self.ids.get(s).or_else(|| self.ids.get(&format!("{prefix}{s}"))).copied().unwrap_or(0)
            }
            other => int(other),
        }
    }

    fn trigger(&mut self, name: String, fields: &[Json]) -> Trigger {
        Trigger {
            name,
            check: float(fields.first()),
            delay: float(fields.get(1)),
            rearm: float(fields.get(2)),
            condition: self.block(fields.get(3)),
            consequence: self.block(fields.get(4)),
        }
    }
}

/// The prefix a table's records are referred to with (`mnu_`, `mt_`), which is not always its id's (`menu_`).
fn prefix_of(atlas: &Atlas, table: &str) -> Option<String> {
    let table = atlas.tables.get(table)?;
    table.ref_tag.as_ref().map(|tag| format!("{tag}_")).or_else(|| table.id_prefix.clone())
}

fn position(x: f64, y: f64) -> Pos {
    Pos { x_um: (x * 1e6) as i64, y_um: (y * 1e6) as i64, ..Pos::default() }
}

/// Loads the final tables into a fresh simulator.
fn load(atlas: Atlas, records: &BTreeMap<String, Vec<Json>>, seed: i64, strict: bool) -> (World, Vm) {
    let empty = Vec::new();
    let mut vm = Vm::new();
    vm.apply_seed(uw_sim::Seed::new().rng_seed(seed));
    vm.step_limit = STEPS;
    let mut host = Host { strict, ..Host::default() };
    host.conditions = Arc::new(atlas.ops.iter().filter(|op| op.can_fail).map(|op| op.name.clone()).collect());

    let mut names: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut shown = BTreeMap::new();
    let mut loader = Loader::new(&atlas);
    for (table, list) in records {
        let Some(prefix) = prefix_of(&atlas, table) else { continue };
        let mut full = Vec::with_capacity(list.len());
        for (index, record) in list.iter().enumerate() {
            let id = format!("{prefix}{}", identifier(&text(items(record).and_then(|fields| fields.first()))));
            // the engine's ID files keep the last record of a doubled name
            loader.ids.insert(id.clone(), index as i64);
            vm.bind_name(id.clone(), index as i64);
            let display = text(items(record).and_then(|fields| fields.get(1)));
            if !display.is_empty() {
                shown.insert(id.clone(), display.trim_start_matches("{!}").to_owned());
            }
            full.push(id);
        }
        names.insert(table.clone(), full);
    }
    let rows = |table: &str| {
        let list = records.get(table).unwrap_or(&empty);
        list.iter().enumerate().filter_map(|(i, record)| Some((i as i64, items(record)?.as_slice())))
    };
    for (id, fields) in rows("strings") {
        loader.strings.insert(id, text(fields.get(1)));
    }

    for (id, f) in rows("factions") {
        vm.faction_names.insert(id, text(f.get(1)));
        // module_factions.py: coherence is the relation of the faction with its own members
        vm.set_relation(id, id, (float(f.get(3)) * 100.0).round() as i64);
        for pair in f.get(4).and_then(items).unwrap_or(&empty) {
            let Some(pair) = items(pair) else { continue };
            let other = loader.reference(pair.first(), "fac_");
            let value = (float(pair.get(1)) * 100.0).round() as i64;
            vm.set_relation(id, other, value);
            vm.set_relation(other, id, value);
        }
        if let Some(color) = f.get(6) {
            vm.faction_colors.insert(id, int(Some(color)));
        }
    }
    for (id, f) in rows("items") {
        vm.item_names.insert(id, text(f.get(1)));
        vm.item_name_plurals.insert(id, text(f.get(1)));
        let flags = int(f.get(3));
        vm.item_flags.insert(id, flags);
        vm.item_types.insert(id, flags & 0xff);
        vm.item_capabilities.insert(id, int(f.get(4)));
        vm.item_values.insert(id, int(f.get(5)));
        vm.item_stats.insert(id, uw_sim::ItemStats::from_packed(big(f.get(6))));
        vm.item_modifier_bits.insert(id, int(f.get(7)));
    }
    for (id, f) in rows("troops") {
        vm.troop_names.insert(id, text(f.get(1)));
        vm.troop_name_plurals.insert(id, text(f.get(2)));
        let flags = int(f.get(3));
        if flags & 0x10 != 0 {
            vm.hero_troops.insert(id);
        }
        vm.set_troop_faction(id, loader.reference(f.get(6), "fac_"));
        let packed = big(f.get(8));
        vm.troop_levels.insert(id, ((packed >> 32) & 0xff) as i64);
        let proficiencies = big(f.get(9));
        let skills = nibbles(f.get(10));
        let state = vm.troop_state_mut(id);
        state.flags = flags;
        state.gender = flags & 0xf;
        for n in 0..4 {
            state.attributes.insert(n, ((packed >> (8 * n)) & if n == 0 { 0x7f } else { 0xff }) as i64);
        }
        for n in 0..7 {
            state.proficiencies.insert(n, ((proficiencies >> (10 * n)) & 0x3ff) as i64);
        }
        for (n, level) in skills.into_iter().enumerate() {
            state.skills.insert(n as i64, level);
        }
        // the first ten places are what the troop wears; the record only fills the bag
        for (n, item) in f.get(7).and_then(items).unwrap_or(&empty).iter().enumerate() {
            let item = items(item).and_then(|pair| pair.first()).unwrap_or(item);
            let item = loader.reference(Some(item), "itm_");
            let slot = uw_sim::TroopInventorySlot { item, ..Default::default() };
            state.inventory.insert(uw_sim::TROOP_EQUIPMENT_SLOTS + n as i64, slot);
        }
    }
    for (id, f) in rows("quests") {
        vm.quest_names.insert(id, text(f.get(1)));
    }
    for (id, f) in rows("party_templates") {
        let stacks = f.get(6).and_then(items).unwrap_or(&empty).iter().filter_map(items).map(|s| {
            let least = int(s.get(1));
            // pmf_is_prisoner = 1 (header_parties.py)
            (loader.reference(s.first(), "trp_"), least, s.get(2).map_or(least, |most| int(Some(most))), int(s.get(3)) & 1 != 0)
        });
        let template = PartyTemplate {
            name: text(f.get(1)),
            flags: int(f.get(2)),
            faction: loader.reference(f.get(4), "fac_"),
            personality: int(f.get(5)),
            stacks: stacks.collect(),
        };
        Arc::make_mut(&mut host.templates).insert(id, template);
    }
    for (id, f) in rows("parties") {
        vm.parties.push(id);
        vm.party_names.insert(id, text(f.get(1)));
        let flags = int(f.get(2));
        // pf_disabled (header_parties.py)
        if flags & 0x100 != 0 {
            vm.v09.party_disabled.insert(id);
        }
        let state = vm.party_state_mut(id);
        state.flags = flags;
        state.icon = flags & 0xff;
        state.template_id = loader.reference(f.get(4), "pt_");
        state.faction = loader.reference(f.get(5), "fac_");
        (state.courage, state.aggressiveness) = (int(f.get(6)) & 0xf, int(f.get(6)) >> 4 & 0xf);
        let (behavior, object) = (int(f.get(7)), loader.reference(f.get(8), "p_"));
        if behavior != 0 && flags & 0x400 == 0 {
            let at = f.get(9).and_then(items).map(|at| position(float(at.first()), float(at.get(1)))).unwrap_or_default();
            vm.set_party_ai(id, uw_sim::PartyAi { behavior, object, target_position: at, ..Default::default() });
        }
        if let Some(at) = f.get(9).and_then(items) {
            vm.set_party_position(id, position(float(at.first()), float(at.get(1))));
        }
        for stack in f.get(10).and_then(items).unwrap_or(&empty) {
            let Some(stack) = items(stack) else { continue };
            let one = PartyStack { troop: loader.reference(stack.first(), "trp_"), count: int(stack.get(1)), wounded: 0 };
            let table = if int(stack.get(2)) & 1 != 0 { &mut vm.party_prisoner_stacks } else { &mut vm.party_member_stacks };
            table.entry(id).or_default().push(one);
        }
    }
    vm.v09.next_spawn_party_id = vm.parties.len() as i64;

    for (id, f) in rows("scripts") {
        let name = text(f.first());
        // `(name, block)`, or `(name, can fail, block)` as header_scripts allows
        let block = loader.block(f[1..].iter().find(|field| items(field).is_some()));
        Arc::make_mut(&mut host.script_names).insert(id, name.clone());
        vm.add_script(name, block.as_ref().clone());
    }
    let mut menus = Vec::new();
    for (_, f) in rows("menus") {
        let mut options = Vec::new();
        for option in f.get(5).and_then(items).unwrap_or(&empty) {
            let Some(o) = items(option) else { continue };
            options.push(MenuOption {
                name: text(o.first()),
                condition: loader.block(o.get(1)),
                text: text(o.get(2)),
                consequence: loader.block(o.get(3)),
            });
        }
        menus.push(Menu { name: format!("mnu_{}", text(f.first())), text: text(f.get(2)), opening: loader.block(f.get(4)), options });
    }
    let mut lines = Vec::new();
    for (_, f) in rows("dialogs") {
        let partner = match f.first() {
            Some(Json::String(s)) => s
                .split('|')
                .map(|part| loader.ids.get(part).or_else(|| loader.constants.get(part)).copied().unwrap_or(0) as u64)
                .fold(0, |all, part| all | part),
            other => int(other) as u64,
        };
        lines.push(Line {
            partner,
            state: text(f.get(1)),
            condition: loader.block(f.get(2)),
            text: text(f.get(3)),
            to: text(f.get(4)),
            consequence: loader.block(f.get(5)),
        });
    }
    let mut triggers = Vec::new();
    for (i, f) in rows("simple_triggers") {
        let consequence = loader.block(f.get(1));
        let check = float(f.first());
        triggers.push(Trigger { name: format!("simple trigger {i} (every {check} h)"), check, delay: 0.0, rearm: 0.0, condition: Block::default(), consequence });
    }
    for (i, f) in rows("triggers") {
        triggers.push(loader.trigger(format!("trigger {i}"), f));
    }
    let mut missions = Vec::new();
    for (_, f) in rows("mission_templates") {
        let name = format!("mt_{}", text(f.first()));
        let list = f.get(5).and_then(items).unwrap_or(&empty).iter().filter_map(items).enumerate();
        let triggers = list.map(|(i, t)| loader.trigger(format!("{name} trigger {i}"), t)).collect();
        let entries = f.get(4).and_then(items).unwrap_or(&empty).iter().filter_map(items).map(|entry| fight::Entry::read(entry, &loader)).collect();
        missions.push(Mission { flags: int(f.get(1)), entries, triggers });
    }
    for (id, f) in rows("presentations") {
        let mut drawn = uw_sim::PresentationTriggers::default();
        for trigger in f.get(3).and_then(items).unwrap_or(&empty).iter().filter_map(items) {
            let ops = loader.block(trigger.get(1));
            // ti_on_presentation_* (header_triggers.py)
            let into = match float(trigger.first()) as i64 {
                -60 => &mut drawn.on_load,
                -61 => &mut drawn.on_run,
                -62 => &mut drawn.on_event_state_change,
                -63 => &mut drawn.on_mouse_enter_leave,
                -64 => &mut drawn.on_mouse_press,
                _ => continue,
            };
            into.extend(ops.iter().cloned());
        }
        vm.register_presentation(id, drawn);
    }
    let skills = rows("skills").map(|(_, f)| text(f.first())).collect();

    host.game_strings = Arc::new(loader.strings);
    for name in loader.unknown {
        host.context = vec!["tables".to_owned()];
        host.problem(format!("unknown name '{name}'"));
    }
    host.context.clear();
    let ids = loader.ids;
    vm.host = Some(host);
    (World { atlas, ids, names, shown, menus, lines, triggers, missions, skills, vars: Vec::new() }, vm)
}

/// The kit's `convert_to_identifier` (process_common.py): how a record's id is spelled in its ID file.
fn identifier(text: &str) -> String {
    let kept = text.chars().filter(|c| !matches!(c, ',' | '|'));
    kept.map(|c| if matches!(c, ' ' | '\'' | '`' | '(' | ')' | '-' | '\t') { '_' } else { c.to_ascii_lowercase() }).collect()
}

/// `Hello World` -> `hello_world`, the way names are written in a project.
fn plain(text: &str) -> String {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    words.join("_")
}

impl World {
    /// The record a typed name means, looked for in `tables` in order: a kit id with or without its prefix, the
    /// project's own name for it, or the name shown in the game.
    fn find(&self, typed: &str, tables: &[&str]) -> Result<(String, i64), String> {
        let typed = typed.trim().trim_matches('"');
        let word = plain(typed);
        let in_tables = |id: &str| tables.iter().any(|t| self.names.get(*t).is_some_and(|list| list.iter().any(|n| n == id)));
        // `KingHarlaus`, as the modder's own text has it, is `king_harlaus`
        let own = uw_core::pascal::snake(typed);
        for name in [typed, word.as_str(), own.as_str()] {
            if let Some(reference) = self.atlas.reference_for(name)
                && in_tables(reference)
            {
                return Ok((reference.to_owned(), self.ids[reference]));
            }
            if in_tables(name) {
                return Ok((name.to_owned(), self.ids[name]));
            }
        }
        for table in tables {
            let Some(prefix) = prefix_of(&self.atlas, table) else { continue };
            // `TryAll`, as the modder's own text has it, is `try_all`
            for word in [word.clone(), uw_core::pascal::snake(typed)] {
                let full = format!("{prefix}{word}");
                if in_tables(&full) {
                    return Ok((full.clone(), self.ids[&full]));
                }
            }
        }
        let every = || tables.iter().filter_map(|t| self.names.get(*t)).flatten();
        if let Some(id) = every().find(|id| self.shown.get(*id).is_some_and(|s| plain(s) == word)) {
            return Ok((id.clone(), self.ids[id]));
        }
        // `ramun` for `ramun_the_slave_trader`, when nobody else has that word
        let mut worded = every().filter(|id| self.name(id).split('_').any(|part| part == word));
        if let (Some(id), None) = (worded.next(), worded.next()) {
            return Ok((id.clone(), self.ids[id]));
        }
        let near: Vec<&str> = every().filter(|id| self.matches(id, &word)).take(6).map(|id| self.name(id)).collect();
        Err(match near.is_empty() || word.is_empty() {
            true => format!("no {} called '{typed}'", tables.join(" or ")),
            false => format!("no '{typed}'; did you mean: {}", near.join(", ")),
        })
    }

    fn matches(&self, id: &str, word: &str) -> bool {
        id.contains(word)
            || self.atlas.game_name(id).is_some_and(|n| n.contains(word))
            || self.shown.get(id).is_some_and(|s| plain(s).contains(word))
    }

    /// What a record is called in the project.
    fn name<'a>(&'a self, id: &'a str) -> &'a str {
        self.atlas.game_name(id).unwrap_or(id)
    }

    /// The shortest word a command finds this menu, party or troop by.
    fn typed<'a>(&'a self, id: &'a str) -> &'a str {
        let table = [("mnu_", "menus"), ("p_", "parties"), ("trp_", "troops")].into_iter().find(|(prefix, _)| id.starts_with(prefix));
        let Some((prefix, table)) = table else { return id };
        let found = |word: &str| self.find(word, &[table]).is_ok_and(|(found, _)| found == id);
        [self.name(id), &id[prefix.len()..]].into_iter().filter(|word| *word != id).find(|word| found(word)).unwrap_or(id)
    }

    fn name_at(&self, table: &str, id: i64) -> String {
        let full = usize::try_from(id).ok().and_then(|id| self.names.get(table)?.get(id));
        full.map_or_else(|| format!("{table} {id}"), |full| self.name(full).to_owned())
    }
}

/// The first of some names, and how many more there are.
fn few(names: &[&str]) -> String {
    let more = if names.len() > 6 { format!(" and {} more", names.len() - 6) } else { String::new() };
    names.iter().take(6).copied().collect::<Vec<_>>().join(", ") + &more
}

fn number(word: &str) -> Option<i64> {
    word.replace('_', "").parse().ok()
}

impl Play {
    fn new(world: World, vm: Vm) -> Self {
        let first = |t: &Trigger| if t.check < 0.0 { f64::INFINITY } else { t.check };
        let clocks = world.triggers.iter().map(|t| Clock { next: first(t), due: None }).collect();
        let now = State { vm, clocks, screen: Screen::Map, seen: Seen::default(), rest: 0, face: Rc::from(""), fight: None, road: map::Road::default() };
        let mut play = Play { world: Rc::new(world), now, saved: None, heard: String::new(), quiet: false, stopped: None, log: None, theirs: None, patience: i64::MAX };
        play.now.seen.members = play.members();
        play
    }

    fn say(&mut self, line: impl AsRef<str>) {
        let line = line.as_ref();
        self.heard.push_str(line);
        self.heard.push('\n');
        if !self.quiet {
            println!("{line}");
        }
    }

    fn vm(&mut self) -> &mut Vm {
        &mut self.now.vm
    }

    /// Text as the game shows it: registers, the player's name, `{sir/madam}` and line breaks (`^`).
    fn shown(&self, raw: &str) -> String {
        let vm = &self.now.vm;
        let mut left = uw_sim::fmt_str::format_string(raw, &vm.regs, &vm.strings);
        let player = vm.troop_names.get(&0).cloned().unwrap_or_default();
        left = left.replace("{playername}", &player);
        let female = vm.troop_state(0).gender == 1;
        let mut out = String::new();
        while let Some(open) = left.find('{') {
            let Some(close) = left[open..].find('}').map(|at| at + open) else { break };
            out.push_str(&left[..open]);
            match left[open + 1..close].split_once('/') {
                Some((man, woman)) => out.push_str(if female { woman } else { man }),
                None => out.push_str(&left[open..=close]),
            }
            left = left[close + 1..].to_owned();
        }
        out.push_str(&left);
        out.replace('^', "\n")
    }

    fn members(&self) -> BTreeMap<i64, i64> {
        let mut found = BTreeMap::new();
        for stack in self.now.vm.party_member_stacks.get(&0).into_iter().flatten() {
            *found.entry(stack.troop).or_insert(0) += stack.count;
        }
        found
    }

    /// Runs one block as `record`; a block that broke off counts as not holding.
    fn run(&mut self, record: &str, ops: &Block) -> bool {
        ops.is_empty() || self.run_with(record, |vm| vm.run_block(ops))
    }

    fn run_with(&mut self, record: &str, run: impl FnOnce(&mut Vm) -> Result<bool, uw_sim::SimError>) -> bool {
        let vm = self.vm();
        vm.steps = 0;
        if let Some(host) = vm.host.as_mut() {
            host.context = vec![record.to_owned()];
        }
        let held = match run(vm) {
            Ok(held) => held,
            Err(error) => {
                let message = match error {
                    uw_sim::SimError::StepLimitExceeded(n) => format!("endless loop? stopped after {n} operations"),
                    other => other.to_string(),
                };
                if let Some(host) = vm.host.as_mut() {
                    host.problem(message.clone());
                    if host.strict {
                        let place = host.context.join(" > ");
                        self.stopped = Some(format!("{place}: {message}"));
                    }
                }
                false
            }
        };
        let steps = self.now.vm.steps;
        if let Some(log) = &mut self.log {
            log.work += steps as u64 + 50;
            match log.records.get_mut(record) {
                Some(most) => *most = steps.max(*most),
                None => drop(log.records.insert(record.to_owned(), steps)),
            }
        }
        self.news();
        held
    }

    /// Runs what a trigger does. One that was stopped by a condition at its beginning did nothing.
    fn does(&mut self, trigger: &str, ops: &Block) {
        if self.run(trigger, ops) {
            self.did(trigger);
        }
    }

    fn did(&mut self, what: &str) {
        if let Some(log) = self.log.as_mut().filter(|log| !log.did.contains(what)) {
            log.did.insert(what.to_owned());
        }
    }

    /// Work that is no operation of a script, for who counts it.
    fn toil(&mut self, work: u64) {
        if let Some(log) = &mut self.log {
            log.work += work;
        }
    }

    /// A line of talk was said.
    fn told(&mut self, line: usize) {
        if let Some(log) = &mut self.log {
            log.said.insert(line);
        }
    }

    /// Writes down what is wrong with the way the module's records follow each other.
    fn wrong(&mut self, record: &str, message: String) {
        if let Some(host) = self.vm().host.as_mut() {
            host.context = vec![record.to_owned()];
            host.problem(message);
        }
        self.news();
    }

    /// A `{word}` nothing stands for is shown to the player as it is.
    fn bare(&mut self, record: &str, text: &str) {
        let left = text.split('{').skip(1).filter_map(|rest| rest.split_once('}')).map(|(word, _)| word);
        let word = left.filter(|word| word.bytes().any(|b| b.is_ascii_alphabetic()) && word.bytes().all(|b| b.is_ascii_alphanumeric() || b"_. +-*[]".contains(&b))).next().map(str::to_owned);
        if let Some(word) = word {
            self.wrong(record, format!("the player reads `{{{word}}}`: nothing stands for it"));
        }
    }

    /// Says what changed for the player since the last time.
    fn news(&mut self) {
        let vm = self.vm();
        let mut said: Vec<String> = Vec::new();
        let messages: Vec<_> = vm.messages.drain(..).chain(vm.log_messages.drain(..)).collect();
        let tutorial = vm.tutorial_message.take().map(|m| m.text);
        for text in messages.into_iter().map(|(text, _)| text).chain(tutorial) {
            let text = self.shown(&text);
            if !text.trim().is_empty() {
                said.push(format!("  * {text}"));
            }
        }
        let vm = &self.now.vm;
        for shown in vm.dialog_boxes.iter().skip(self.now.seen.boxes) {
            said.push(format!("  [box] {}", self.shown(&shown.text)));
        }
        for asked in vm.question_boxes.iter().skip(self.now.seen.questions) {
            said.push(format!("  [question] {}", self.shown(&asked.text)));
        }
        let quests = [
            (&vm.quest_active, &self.now.seen.active, "started"),
            (&vm.quest_succeeded, &self.now.seen.succeeded, "succeeded"),
            (&vm.quest_failed, &self.now.seen.failed, "failed"),
        ];
        for (now, before, word) in quests {
            for quest in now.difference(before) {
                let title = vm.quest_names.get(quest).cloned().unwrap_or_default();
                said.push(format!("  quest {word}: {}", self.shown(&title)));
            }
        }
        let gold = vm.troop_gold.get(&0).copied().unwrap_or(0);
        if gold != self.now.seen.gold {
            said.push(format!("  gold {:+} (now {gold})", gold - self.now.seen.gold));
        }
        let members = self.members();
        let everyone: BTreeSet<i64> = members.keys().chain(self.now.seen.members.keys()).copied().collect();
        for troop in everyone {
            let count = |of: &BTreeMap<i64, i64>| of.get(&troop).copied().unwrap_or(0);
            let change = count(&members) - count(&self.now.seen.members);
            if change != 0 {
                let name = vm.troop_names.get(&troop).cloned().unwrap_or_default();
                said.push(format!("  your party: {change:+} {name}"));
            }
        }
        let problems = vm.host.as_ref().map_or(&[][..], |host| &host.problems);
        for problem in problems.iter().skip(self.now.seen.problems).filter(|problem| self.is_theirs(&problem.record, &problem.message)) {
            said.push(format!("  ! {}: {}", problem.record, problem.message));
        }
        self.now.seen = Seen {
            gold,
            members,
            active: (*vm.quest_active).clone(),
            succeeded: (*vm.quest_succeeded).clone(),
            failed: (*vm.quest_failed).clone(),
            boxes: vm.dialog_boxes.len(),
            questions: vm.question_boxes.len(),
            problems: problems.len(),
        };
        for line in said {
            self.say(line);
        }
    }

    /// Forgets the screens asked for earlier, so [`Play::follow`] sees only what the next blocks ask for.
    fn listen(&mut self) {
        let vm = self.vm();
        vm.current_menu = None;
        vm.screen_returned = false;
        vm.mission_screen = false;
        vm.current_presentation = None;
        vm.v09.current_screen.clear();
        vm.v09.conversation_active = false;
        vm.v09.rest_calls.clear();
    }

    /// Goes where the blocks that just ran asked to go. `false` when they asked for nothing.
    fn follow(&mut self, back: Option<usize>, trigger: bool, depth: usize) -> bool {
        if depth > CHAIN {
            if let Some(host) = self.vm().host.as_mut() {
                host.problem("menus and conversations keep opening each other");
            }
            self.news();
            self.now.screen = Screen::Map;
            return true;
        }
        let vm = self.vm();
        let menu = vm.current_menu.and_then(|id| usize::try_from(id).ok());
        let screen = std::mem::take(&mut vm.v09.current_screen);
        let talk = std::mem::take(&mut vm.v09.conversation_active).then_some(vm.v09.conversation_troop);
        let rest: i64 = vm.v09.rest_calls.drain(..).map(|call| call.1).sum();
        let scene = std::mem::take(&mut vm.mission_screen);
        let returned = vm.screen_returned || screen == "map";
        let drawn = vm.current_presentation.filter(|id| vm.presentations.contains_key(id));
        let presentation = if drawn.is_some() { None } else { vm.current_presentation.take() };
        let (place, mission) = (vm.current_scene, vm.jump_mission_template);
        self.now.rest += rest;
        if let Some(id) = presentation {
            let name = self.world.name_at("presentations", id);
            self.say(format!("(the screen {name} opens; screens are not drawn here)"));
        }
        if drawn.is_some() {
            self.show_drawn(menu.or(back));
            return true;
        }
        if scene {
            let place = place.map_or_else(|| "a scene".to_owned(), |id| self.world.name_at("scenes", id));
            let what = mission.map_or_else(String::new, |id| format!(" ({})", self.world.name_at("mission_templates", id)));
            self.say(format!("A 3D scene starts: {place}{what}. Play it (fight, wait 5 seconds, press f), or say win, lose or leave."));
            self.now.fight = None;
            self.now.screen = Screen::Scene { mission: mission.and_then(|id| usize::try_from(id).ok()), menu: menu.or(back) };
            return true;
        }
        if let Some(troop) = talk {
            let state = if trigger && screen != "map_conversation" { "event_triggered" } else { "start" };
            self.talk(troop, state, menu.or(back), depth + 1);
            return true;
        }
        if let Some(menu) = menu {
            self.open(menu, depth + 1);
            return true;
        }
        if returned {
            self.now.screen = Screen::Map;
            self.say("(back on the map)");
            return true;
        }
        if !screen.is_empty() {
            self.say(format!("(the game's {} screen opens and closes)", screen.replace('_', " ")));
        }
        false
    }

    fn open(&mut self, id: usize, depth: usize) {
        let world = Rc::clone(&self.world);
        let Some(menu) = world.menus.get(id) else {
            self.say(format!("  ! there is no menu number {id}"));
            return;
        };
        self.listen();
        self.now.screen = Screen::Menu { id, options: Vec::new() };
        self.did(&menu.name);
        self.run(&menu.name, &menu.opening);
        if !self.follow(None, false, depth) {
            self.show_menu();
        }
    }

    fn show_menu(&mut self) {
        let world = Rc::clone(&self.world);
        let Screen::Menu { id, .. } = self.now.screen else { return };
        let menu = &world.menus[id];
        let title = self.shown(&menu.text);
        self.bare(&menu.name, &title);
        let begun = self.heard.len();
        self.say(format!("== {} ==", drawn::title(world.name(&menu.name))));
        self.say(title);
        let mut options = Vec::new();
        for (index, option) in menu.options.iter().enumerate() {
            if self.run(&format!("{} option {}", menu.name, option.name), &option.condition) {
                let line = self.shown(&option.text);
                options.push((index, line.clone()));
                self.bare(&format!("{} option {}", menu.name, option.name), &line);
                self.say(format!(" {}. {line}", options.len()));
            }
        }
        if options.is_empty() {
            self.say(" (no options)");
        }
        self.now.face = Rc::from(self.heard.get(begun..).unwrap_or_default().trim_end());
        self.now.screen = Screen::Menu { id, options };
    }

    fn pick(&mut self, choice: usize) -> Result<(), String> {
        let world = Rc::clone(&self.world);
        match self.now.screen.clone() {
            Screen::Menu { id, options } => {
                let menu = &world.menus[id];
                let (index, _) = choice.checked_sub(1).and_then(|n| options.get(n)).ok_or("there is no such option")?;
                let option = &menu.options[*index];
                if let Some(log) = &mut self.log {
                    log.picked.insert(format!("{} option {}", menu.name, option.name));
                }
                self.listen();
                self.run(&format!("{} option {}", menu.name, option.name), &option.consequence);
                if !self.follow(Some(id), false, 0) {
                    self.rest_in(id);
                }
                self.rest();
                Ok(())
            }
            Screen::Talk { options, menu } => {
                let (line, repeat, said) =
                    choice.checked_sub(1).and_then(|n| options.get(n)).cloned().ok_or("there is no such answer")?;
                self.say(format!("You: {said}"));
                self.listen();
                self.vm().v09.repeat_object = repeat;
                self.told(line);
                self.run(&line_name(line, &world.lines[line]), &world.lines[line].consequence);
                self.speak(&world.lines[line].to, menu, 0);
                self.rest();
                Ok(())
            }
            Screen::Drawn { .. } => self.touch(choice, None),
            _ => Err("nothing to choose from; try `menu`, `talk` or `help`".to_owned()),
        }
    }

    fn talk(&mut self, troop: i64, state: &str, menu: Option<usize>, depth: usize) {
        self.vm().v09.conversation_troop = troop;
        let name = self.now.vm.troop_names.get(&troop).cloned().unwrap_or_default();
        self.say(format!("-- talking to {name} --"));
        self.listen();
        self.speak(state, menu, depth);
    }

    /// Whether a line can be said to the person the player talks to.
    fn suits(&self, line: &Line) -> bool {
        let who = line.partner & 0xfff;
        if line.partner & PARTY_TPL != 0 {
            let party = self.now.vm.v09.encountered_party;
            return party >= 0 && self.now.vm.party_state(party).template_id as u64 == who;
        }
        who == ANYONE || who as i64 == self.now.vm.v09.conversation_troop
    }

    /// Goes through the lines from `state` until the player has to answer or the conversation ends.
    fn speak(&mut self, state: &str, menu: Option<usize>, depth: usize) {
        let world = Rc::clone(&self.world);
        let mut state = state.to_owned();
        let mut last: Option<String> = None;
        for _ in 0..CHAIN {
            if state == "close_window" {
                return self.hang_up(menu, depth);
            }
            let mut options = Vec::new();
            let mut next = None;
            for (index, line) in world.lines.iter().enumerate() {
                if line.state != state || !self.suits(line) {
                    continue;
                }
                let name = line_name(index, line);
                if line.partner & PLYR == 0 {
                    if self.run(&name, &line.condition) {
                        let text = self.shown(&line.text);
                        let who = self.now.vm.troop_names.get(&self.now.vm.v09.conversation_troop).cloned().unwrap_or_default();
                        self.say(format!("{who}: {text}"));
                        self.told(index);
                        last = Some(name.clone());
                        self.run(&name, &line.consequence);
                        next = Some(line.to.clone());
                        break;
                    }
                    continue;
                }
                // `repeat_for_*`: the line is offered once for each faction, party, troop or number
                let objects = match line.partner >> 12 & 0xf {
                    1 => 0..world.names.get("factions").map_or(0, Vec::len) as i64,
                    2 => 0..self.now.vm.parties.iter().max().map_or(0, |last| last + 1),
                    3 => 0..world.names.get("troops").map_or(0, Vec::len) as i64,
                    4 => 0..100,
                    5 => 0..1000,
                    _ => 0..1,
                };
                for object in objects {
                    self.vm().v09.repeat_object = object;
                    if self.run(&name, &line.condition) {
                        options.push((index, object, self.shown(&line.text)));
                    }
                }
            }
            match next {
                Some(to) => state = to,
                None if options.is_empty() => {
                    if let Some(last) = &last {
                        self.wrong(last, format!("the talk breaks off: nobody has anything to say at '{state}'"));
                    }
                    self.say(format!("(nobody has a line for '{state}'; the conversation ends)"));
                    return self.hang_up(menu, depth);
                }
                None => {
                    for (n, (_, _, text)) in options.iter().enumerate() {
                        self.say(format!(" {}. {text}", n + 1));
                    }
                    self.now.screen = Screen::Talk { options, menu };
                    return;
                }
            }
        }
        if let Some(host) = self.vm().host.as_mut() {
            host.problem(format!("the conversation goes round and round at '{state}'"));
        }
        self.news();
        self.hang_up(menu, depth);
    }

    /// The end of a conversation: where its lines asked to go, else the menu it began in, else the map.
    fn hang_up(&mut self, menu: Option<usize>, depth: usize) {
        self.say("(the conversation ends)");
        self.now.screen = Screen::Map;
        if !self.follow(menu, false, depth + 1)
            && let Some(menu) = menu
        {
            self.open(menu, depth + 1);
        }
    }

    /// Ends a scene: for `win` / `lose` the mission's own triggers that wait for that outcome run first.
    fn finish(&mut self, outcome: &str) -> Result<(), String> {
        let Screen::Scene { mission, menu } = self.now.screen.clone() else {
            return Err(format!("no scene is open, so there is nothing to {outcome}"));
        };
        let world = Rc::clone(&self.world);
        self.cut_short(outcome);
        self.listen();
        let waits_for = match outcome {
            // when one team is left the fight is over, whoever won it
            "win" => ["all_enemies_defeated", "num_active_teams_le"],
            "lose" => ["main_hero_fallen", "num_active_teams_le"],
            _ => ["", ""],
        };
        self.vm().v09.main_hero_fallen_flag = outcome == "lose";
        for trigger in mission.and_then(|id| world.missions.get(id)).into_iter().flat_map(|m| &m.triggers) {
            if trigger.condition.iter().any(|op| waits_for.contains(&op.name.as_str()) && !op.neg) && self.run(&trigger.name, &trigger.condition) {
                self.does(&trigger.name, &trigger.consequence);
            }
        }
        self.vm().v09.main_hero_fallen_flag = false;
        self.clear_fight();
        self.scene_ends(outcome, menu);
        Ok(())
    }

    /// Back to where the scene was opened from, or to where its triggers asked to go.
    fn scene_ends(&mut self, how: &str, menu: Option<usize>) {
        self.vm().mission_screen = false;
        self.vm().jump_mission_template = None;
        self.say(format!("(the scene ends: {how})"));
        self.now.screen = Screen::Map;
        if !self.follow(menu, false, 0) {
            match menu {
                Some(menu) => self.open(menu, 0),
                None => self.say("(back on the map)"),
            }
        }
        self.rest();
    }

    /// Lets the hours of a `rest_for_hours` pass once the player is on the map.
    fn rest(&mut self) {
        if matches!(self.now.screen, Screen::Map) && self.now.rest > 0 {
            let hours = std::mem::take(&mut self.now.rest).min(self.patience);
            self.say(format!("(resting for {hours} hours)"));
            self.wait(hours);
        }
    }

    /// An option of menu `id` opened nothing: the hours it asked to rest pass, then the menu is there again.
    fn rest_in(&mut self, id: usize) {
        if self.now.rest > 0 {
            self.now.screen = Screen::Map;
            self.rest();
            if self.stopped.is_some() || !matches!(self.now.screen, Screen::Map) {
                return;
            }
            self.now.screen = Screen::Menu { id, options: Vec::new() };
        }
        self.show_menu();
    }

    fn wait(&mut self, hours: i64) {
        for passed in 1..=hours {
            self.vm().advance_game_hours(1);
            self.hour();
            if self.stopped.is_some() {
                return;
            }
            if !matches!(self.now.screen, Screen::Map) {
                if passed < hours {
                    self.say(format!("(stopped after {passed} of {hours} hours)"));
                }
                return;
            }
        }
        let vm = &self.now.vm;
        let line = format!("(day {}, {:02}:00)", vm.current_hours / 24 + 1, vm.time_of_day);
        self.say(line);
    }

    /// Fires every map trigger due in the hour that just passed.
    fn hour(&mut self) {
        if let Some(party) = self.ride() {
            let name = self.now.vm.party_names.get(&party).cloned().unwrap_or_default();
            self.say(format!("{name} catches up with you."));
            self.meet(party, true);
            if !matches!(self.now.screen, Screen::Map) {
                return;
            }
        }
        self.battles();
        let world = Rc::clone(&self.world);
        let now = self.now.vm.current_hours as f64;
        for (index, trigger) in world.triggers.iter().enumerate() {
            loop {
                let clock = self.now.clocks[index].clone();
                if let Some(due) = clock.due {
                    if due > now {
                        break;
                    }
                    self.fire(&trigger.name, &trigger.consequence);
                    let next = if trigger.rearm >= ONCE { f64::INFINITY } else { due + trigger.rearm.max(trigger.check) };
                    self.now.clocks[index] = Clock { next, due: None };
                } else if clock.next <= now {
                    let at = clock.next;
                    self.now.clocks[index].next = if trigger.check > 0.0 { at + trigger.check } else { now + 1.0 };
                    self.listen();
                    if self.run(&trigger.name, &trigger.condition) {
                        self.now.clocks[index].due = Some(at + trigger.delay);
                    }
                } else {
                    break;
                }
                // `check 0` with nothing to wait for: once an hour is enough
                if trigger.check <= 0.0 && self.now.clocks[index].due.is_none() {
                    let next = &mut self.now.clocks[index].next;
                    *next = next.max(now + 1.0);
                }
                if self.stopped.is_some() || !matches!(self.now.screen, Screen::Map) {
                    return;
                }
            }
        }
    }

    fn fire(&mut self, name: &str, ops: &Block) {
        self.listen();
        self.does(name, ops);
        self.follow(None, true, 0);
    }

    fn go(&mut self, party: i64) {
        let place = self.now.vm.party_position(party);
        let name = self.now.vm.party_names.get(&party).cloned().unwrap_or_default();
        self.say(format!("You reach {name} (travel takes no time here)."));
        self.vm().set_party_position(0, place);
        self.stand(party);
        self.meet(party, false);
    }

    /// The player and a party meet; `attacked`: it came for them.
    fn meet(&mut self, party: i64, attacked: bool) {
        let world = Rc::clone(&self.world);
        if !attacked {
            self.stand(party);
        }
        let vm = self.vm();
        vm.v09.encountered_party_attacker = attacked;
        vm.v09.encountered_party = party;
        vm.v09.encountered_party2 = -1;
        vm.v09.encounter_active = true;
        // the person who speaks for a party is its first member
        vm.v09.conversation_troop = vm.party_member_stacks.get(&party).and_then(|s| s.first()).map_or(-1, |s| s.troop);
        vm.trigger_params = vec![party, -1];
        self.listen();
        // ti_on_party_encounter (header_triggers.py)
        for trigger in world.triggers.iter().filter(|t| t.check == -6.0) {
            self.does(&trigger.name, &trigger.consequence);
        }
        // "called from the game engine whenever player party encounters another party" (module_scripts.py)
        self.call("game_event_party_encounter", &[party, -1]);
        if !self.follow(None, false, 0) {
            self.say("(nothing happens)");
        }
        self.rest();
    }

    fn call(&mut self, script: &str, params: &[i64]) -> bool {
        let mut args = vec![Arg::Name(format!("script_{script}"))];
        args.extend(params.iter().map(|n| Arg::Int(*n)));
        self.run_with(&format!("script_{script}"), |vm| vm.run_ops(&[Op::new("call_script", args)]))
    }

    /// A number behind a word: a literal, a global, a register or a record's id.
    fn operand(&self, word: &str) -> Result<i64, String> {
        if let Some(n) = number(word) {
            return Ok(n);
        }
        if let Some(value) = self.var(word) {
            return Ok(value);
        }
        if word.starts_with('$') {
            return Ok(self.now.vm.global(word));
        }
        if let Some(n) = word.strip_prefix("reg").and_then(|n| n.parse::<usize>().ok()).filter(|n| *n < 128) {
            return Ok(self.now.vm.regs[n]);
        }
        let tables = ["troops", "parties", "factions", "quests", "items", "menus", "scenes", "strings", "party_templates", "skills", "presentations"];
        self.world.find(word, &tables).map(|(_, id)| id)
    }

    /// The value of something `expect` can ask for.
    fn value(&self, thing: &str) -> Result<i64, String> {
        let world = &self.world;
        let vm = &self.now.vm;
        let thing = thing.trim();
        let gold = |troop: i64| vm.troop_gold.get(&troop).copied().unwrap_or(0);
        if let Some(value) = self.var(thing) {
            return Ok(value);
        }
        let (word, rest) = thing.split_once(' ').unwrap_or((thing, ""));
        let rest = rest.trim().trim_start_matches("of ");
        if let Some(found) = self.of_fight(word, rest) {
            return found;
        }
        match (word, rest) {
            ("gold", "") => return Ok(gold(0)),
            ("gold", who) => return Ok(gold(world.find(who, &["troops"])?.1)),
            ("hours", "") => return Ok(vm.current_hours),
            ("day", "") => return Ok(vm.current_hours / 24 + 1),
            ("problems", "") => return Ok(vm.host.as_ref().map_or(0, |host| host.problems.len() as i64)),
            ("menu", "") => {
                return Ok(if let Screen::Menu { id, .. } = &self.now.screen { *id as i64 } else { -1 });
            }
            ("relation", pair) => {
                let (a, b) = pair.split_once(" and ").ok_or("say: relation A and B")?;
                return Ok(vm.relation(world.find(a, &["factions"])?.1, world.find(b, &["factions"])?.1));
            }
            // 0 not taken, 1 active, 2 succeeded, 3 failed
            ("quest", name) if !name.is_empty() => {
                let id = world.find(name, &["quests"])?.1;
                let state = [&vm.quest_failed, &vm.quest_succeeded, &vm.quest_active];
                return Ok(state.iter().position(|set| set.contains(&id)).map_or(0, |at| 3 - at as i64));
            }
            ("troops", name) if !name.is_empty() => {
                let id = world.find(name, &["troops"])?.1;
                return Ok(self.members().get(&id).copied().unwrap_or(0));
            }
            ("item", name) if !name.is_empty() => {
                let id = world.find(name, &["items"])?.1;
                // what a record gives its troop has no number of its own: it is one
                return Ok(vm.troop_state(0).inventory.values().filter(|slot| slot.item == id).map(|slot| slot.amount.max(1)).sum());
            }
            ("size", name) if !name.is_empty() => {
                let id = world.find(name, &["parties"])?.1;
                return Ok(vm.party_member_stacks.get(&id).into_iter().flatten().map(|s| s.count).sum());
            }
            ("skill" | "slot", what) => {
                let (what, who) = what.split_once(" of ").ok_or_else(|| format!("say: {word} <which> of <whom>"))?;
                if word == "skill" {
                    let at = world.skills.iter().position(|s| *s == plain(what)).ok_or_else(|| format!("no skill called '{what}'"))?;
                    return Ok(vm.troop_state(world.find(who, &["troops"])?.1).skills.get(&(at as i64)).copied().unwrap_or(0));
                }
                let constant = || world.atlas.constant(what).and_then(|c| c.value.as_i64());
                let slot = number(what).or_else(constant).ok_or_else(|| format!("no slot called '{what}'"))?;
                let (id, n) = world.find(who, &["troops", "parties", "factions", "quests", "items", "scenes"])?;
                let space = match id.split('_').next() {
                    Some("trp") => SlotSpace::Troop,
                    Some("p") => SlotSpace::Party,
                    Some("fac") => SlotSpace::Faction,
                    Some("qst") => SlotSpace::Quest,
                    Some("itm") => SlotSpace::Item,
                    _ => SlotSpace::Scene,
                };
                return Ok(vm.slot(space, n, slot));
            }
            _ => {}
        }
        if thing.contains(' ') {
            return self.operand(thing).map_err(|_| format!("I don't know '{thing}'; see `help` for what expect can ask"));
        }
        if let Some(global) = self.global_name(thing) {
            return Ok(vm.global(&global));
        }
        self.operand(thing).map_err(|_| format!("I don't know '{thing}'; `uw play` asks for a variable by its name, and `help` lists the rest"))
    }

    /// One of the mod's own variables, as the mod writes it (`letterTo`) or as a global (`$letter_to`).
    fn own_var(&self, word: &str) -> Option<&(String, i64, bool)> {
        // these always mean the game's; `$gold` is the mod's
        if ["gold", "hours", "day", "problems"].contains(&word.trim()) {
            return None;
        }
        let name = uw_core::pascal::snake(word.trim().trim_start_matches('$'));
        self.world.vars.iter().find(|(own, ..)| *own == name)
    }

    fn var(&self, word: &str) -> Option<i64> {
        let (_, slot, thing) = self.own_var(word)?;
        Some(self.now.vm.slot(SlotSpace::Troop, 0, *slot) - i64::from(*thing))
    }

    /// `TavernKeeper` in Praven is `town_6_tavernkeeper`.
    fn of_this_town(&self, who: &str) -> Option<String> {
        let town = self.now.vm.globals.get("$current_town")? - self.world.ids.get("p_town_1")? + 1;
        let bare = |name: &str| name.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
        let start = format!("trp_town_{town}_");
        let keepers = self.world.names.get("troops")?;
        keepers.iter().find(|id| id.strip_prefix(&start).is_some_and(|name| bare(name) == bare(who))).cloned()
    }

    /// The global a word means: `$name`, the project's own name for one, or `name` when the module has `$name`.
    fn global_name(&self, word: &str) -> Option<String> {
        if let Some(reference) = self.world.atlas.reference_for(word).filter(|r| r.starts_with('$')) {
            return Some(reference.to_owned());
        }
        if word.starts_with('$') {
            return Some(word.to_owned());
        }
        let dollar = format!("${word}");
        if self.now.vm.globals.contains_key(&dollar) {
            return Some(dollar);
        }
        // `playerHonor`, and `HonourDuel.won` of a mission of the modder's own
        let name = uw_core::pascal::snake(word);
        if let Some(mission) = name.strip_suffix(".won") {
            let won = format!("${mission}_mission_won");
            return self.now.vm.globals.contains_key(&won).then_some(won);
        }
        self.world.atlas.global(&name).map(|global| format!("${global}"))
    }

    /// A party by its number, or by a global that holds it: one that came into being has no name of its own.
    fn party(&self, said: &str) -> Option<i64> {
        let said = said.trim();
        let held = || said.strip_prefix('$').and_then(|_| self.global_name(said)).map(|name| self.now.vm.global(&name));
        number(said).or_else(|| self.var(said)).or_else(held).filter(|id| self.now.vm.parties.contains(id))
    }

    fn see(&mut self, what: &str) -> Result<(), String> {
        if let Ok(value) = self.value(what)
            && (self.own_var(what).is_some() || self.global_name(what).is_some() || what.contains(' ') || ["gold", "hours", "day", "problems"].contains(&what))
        {
            self.say(format!("{what} = {value}"));
            return Ok(());
        }
        let world = Rc::clone(&self.world);
        let known = |party: i64| (world.names.get("parties").and_then(|names| names.get(party as usize)).cloned().unwrap_or_else(|| "p_new".to_owned()), party);
        let (id, n) = self.party(what).map_or_else(|| world.find(what, &["troops", "parties", "factions", "quests", "items", "scenes"]), |party| Ok(known(party)))?;
        let vm = &self.now.vm;
        let shown = if id.starts_with("p_") { vm.party_names.get(&n) } else { world.shown.get(&id) }.cloned().unwrap_or_default();
        let mut lines = vec![format!("{} ({id}, number {n}): {}", world.name(&id), self.shown(&shown))];
        let stacks = |list: Option<&Vec<PartyStack>>| {
            let each = list.into_iter().flatten().map(|s| format!("{} {}", s.count, vm.troop_names.get(&s.troop).cloned().unwrap_or_default()));
            each.collect::<Vec<_>>().join(", ")
        };
        let space = if id.starts_with("trp_") {
            let state = vm.troop_state(n);
            let level = vm.troop_levels.get(&n).copied().unwrap_or(0);
            let gold = vm.troop_gold.get(&n).copied().unwrap_or(0);
            lines.push(format!("  level {level}, gold {gold}, faction {}", world.name_at("factions", vm.troop_faction(n))));
            let attribute = |n: i64| state.attributes.get(&n).copied().unwrap_or(0);
            lines.push(format!("  strength {}, agility {}, intelligence {}, charisma {}", attribute(0), attribute(1), attribute(2), attribute(3)));
            let skills = state.skills.iter().filter(|(_, level)| **level > 0);
            let skills: Vec<String> = skills.filter_map(|(at, level)| Some(format!("{} {level}", world.skills.get(*at as usize)?))).collect();
            lines.push(format!("  skills: {}", skills.join(", ")));
            let items = state.inventory.values().filter(|slot| slot.item >= 0);
            let items: Vec<String> = items.map(|slot| vm.item_names.get(&slot.item).cloned().unwrap_or_default()).collect();
            lines.push(format!("  items: {}", items.join(", ")));
            Some(SlotSpace::Troop)
        } else if id.starts_with("p_") {
            let at = vm.party_position(n);
            let faction = world.name_at("factions", vm.party_state(n).faction);
            lines.push(format!("  faction {faction}, at {:.1}, {:.1}", at.x_um as f64 / 1e6, at.y_um as f64 / 1e6));
            lines.push(format!("  members: {}", stacks(vm.party_member_stacks.get(&n))));
            lines.push(format!("  prisoners: {}", stacks(vm.party_prisoner_stacks.get(&n))));
            Some(SlotSpace::Party)
        } else if id.starts_with("fac_") {
            let others = vm.relations.iter().filter(|((a, b), value)| *a == n && *b != n && **value != 0);
            let others: Vec<String> = others.map(|((_, b), value)| format!("{} {value}", world.name_at("factions", *b))).collect();
            lines.push(format!("  relations: {}", others.join(", ")));
            Some(SlotSpace::Faction)
        } else if id.starts_with("qst_") {
            let state = ["not taken", "active", "succeeded", "failed"];
            lines.push(format!("  {}", state[self.value(&format!("quest {id}"))? as usize]));
            Some(SlotSpace::Quest)
        } else if id.starts_with("itm_") {
            lines.push(format!("  value {}", vm.item_values.get(&n).copied().unwrap_or(0)));
            Some(SlotSpace::Item)
        } else {
            Some(SlotSpace::Scene)
        };
        if let Some(space) = space {
            let slots = vm.slots.of(space, n).filter(|(_, value)| *value != 0);
            let slots: Vec<String> = slots.map(|(slot, value)| format!("{slot}={value}")).collect();
            if !slots.is_empty() {
                lines.push(format!("  slots: {}", slots.join(" ")));
            }
        }
        for line in lines {
            self.say(line);
        }
        Ok(())
    }

    fn expect(&mut self, rest: &str) -> Result<(), String> {
        let (word, tail) = rest.split_once(' ').unwrap_or((rest, ""));
        if word == "no" || word == "not" {
            return match self.expect(tail) {
                Ok(()) => Err(format!("did not expect {tail}")),
                Err(_) => Ok(()),
            };
        }
        let wanted = tail.trim().trim_matches('"');
        if word == "text" {
            let flat = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
            return match flat(&self.heard).contains(&flat(wanted)) {
                true => Ok(()),
                false => Err(format!("expected the text \"{wanted}\"; what was shown:\n{}", self.heard.trim_end())),
            };
        }
        if word == "option" {
            return self.option(wanted).map(|_| ());
        }
        let words: Vec<&str> = rest.split_whitespace().collect();
        let at = words.iter().position(|w| ["=", "==", "is", "!=", "<", ">", "<=", ">="].contains(w));
        let at = at.ok_or("say: expect <thing> = <value>")?;
        let (thing, right) = (words[..at].join(" "), words[at + 1..].join(" "));
        if matches!(self.now.screen, Screen::Scene { .. }) && Play::asks_fight(words[0]) && self.var(words[0]).is_none() {
            self.enter()?;
        }
        if thing == "menu" && matches!(words[at], "=" | "==" | "is" | "!=") && right != "none" && self.world.find(&right, &["menus"]).is_err() {
            // a screen of the mod's own is asked for like a menu
            if let Ok((_, wanted)) = self.world.find(&right, &["presentations"]) {
                let open = self.now.vm.current_presentation.filter(|_| matches!(self.now.screen, Screen::Drawn { .. }));
                if (open == Some(wanted)) == (words[at] != "!=") {
                    return Ok(());
                }
                let there = open.map_or_else(|| "it is not open".to_owned(), |id| format!("the screen {} is open", self.world.name_at("presentations", id)));
                return Err(format!("expected {rest}, but {there}"));
            }
        }
        let left = self.value(&thing)?;
        let value = match thing.as_str() {
            "menu" if right == "none" => -1,
            "menu" => self.world.find(&right, &["menus"])?.1,
            _ => self.value(&right)?,
        };
        let holds = match words[at] {
            "=" | "==" | "is" => left == value,
            "!=" => left != value,
            "<" => left < value,
            ">" => left > value,
            "<=" => left <= value,
            _ => left >= value,
        };
        let left = if thing == "menu" && left >= 0 { self.world.name_at("menus", left) } else { left.to_string() };
        if holds { Ok(()) } else { Err(format!("expected {rest}, but {thing} is {left}")) }
    }

    /// The number of the shown option whose text contains `wanted`.
    /// The number of the option that says `wanted`.
    fn option(&self, wanted: &str) -> Result<usize, String> {
        let (texts, fits) = self.options_with(wanted);
        fits.first().map(|at| at + 1).ok_or_else(|| {
            format!("no option says \"{wanted}\"; there is: {}", if texts.is_empty() { "nothing to choose".to_owned() } else { texts.join(" | ") })
        })
    }

    /// As [`Play::option`], but on a screen of the mod, where every line of a list may say the same, only when one fits.
    fn the_option(&self, wanted: &str) -> Result<usize, String> {
        let (texts, fits) = self.options_with(wanted);
        if matches!(self.now.screen, Screen::Drawn { .. }) && fits.len() > 1 {
            let there: Vec<String> = fits.iter().map(|at| format!("{}. {}", at + 1, texts[*at])).collect();
            return Err(format!("\"{wanted}\" fits {} things; say more of the one you mean, or its number: {}", fits.len(), there.join(" | ")));
        }
        self.option(wanted)
    }

    /// What can be chosen, and which of it `wanted` fits best: the whole text first, then a part of it.
    fn options_with(&self, wanted: &str) -> (Vec<String>, Vec<usize>) {
        let texts: Vec<String> = match &self.now.screen {
            Screen::Menu { options, .. } => options.iter().map(|o| o.1.clone()).collect(),
            Screen::Talk { options, .. } => options.iter().map(|o| o.2.clone()).collect(),
            Screen::Drawn { parts, .. } => parts.iter().map(|part| if part.of.is_empty() { part.said.clone() } else { format!("{}: {}", part.of, part.said) }).collect(),
            _ => Vec::new(),
        };
        let wanted = wanted.to_lowercase();
        let those = |fits: &dyn Fn(usize) -> bool| (0..texts.len()).filter(|at| fits(*at)).collect::<Vec<_>>();
        let mut fits = Vec::new();
        if let Screen::Drawn { parts, .. } = &self.now.screen {
            fits = those(&|at| parts[at].said.to_lowercase() == wanted || texts[at].to_lowercase() == wanted);
        }
        if fits.is_empty() {
            fits = those(&|at| texts[at].to_lowercase().contains(&wanted));
        }
        // `Praven: Upgrade` is the Upgrade in the line that begins with Praven, whatever else that line says
        if let (true, Screen::Drawn { parts, .. }, Some((row, what))) = (fits.is_empty(), &self.now.screen, wanted.split_once(": ")) {
            let begins = |of: &str| of.to_lowercase().strip_prefix(row.trim()).is_some_and(|rest| !rest.starts_with(char::is_alphanumeric));
            fits = those(&|at| begins(&parts[at].of) && parts[at].said.to_lowercase() == what.trim());
            if fits.is_empty() {
                fits = those(&|at| begins(&parts[at].of) && parts[at].said.to_lowercase().contains(what.trim()));
            }
        }
        (texts, fits)
    }

    fn is_theirs(&self, record: &str, message: &str) -> bool {
        self.theirs.as_ref().is_none_or(|theirs| theirs.records.contains(record) && !theirs.old.contains(&(record.to_owned(), message.to_owned())))
    }

    /// `all`: also what is wrong in the game's own records, and what this play leaves out.
    fn problems(&mut self, all: bool) {
        let Some(mut host) = self.now.vm.host.clone() else { return };
        if !all && self.theirs.is_some() {
            let before = host.problems.len();
            host.problems.retain(|p| self.is_theirs(&p.record, &p.message));
            for missed in [&mut host.unmodelled, &mut host.recorded, &mut host.rough] {
                missed.values_mut().for_each(|ways| ways.retain(|way| self.theirs.as_ref().is_none_or(|theirs| !theirs.missed.contains(way) && way.iter().any(|record| theirs.records.contains(record)))));
                missed.retain(|_, ways| !ways.is_empty());
            }
            let left = before - host.problems.len();
            if host.problems.is_empty() {
                self.say(if host.unmodelled.is_empty() && host.recorded.is_empty() { "No problems in what you wrote." } else { "No problems in what you wrote, as far as play can tell." });
            }
            if left > 0 {
                self.say(format!("({left} in the game's own records, which you did not change: `problems all`)"));
            }
        } else if host.problems.is_empty() && host.unmodelled.is_empty() && host.recorded.is_empty() {
            return self.say("No problems.");
        }
        if self.theirs.is_some() && !all && !host.rough.is_empty() {
            let ops: Vec<&str> = host.rough.keys().map(String::as_str).collect();
            self.say(format!("By a rough model of the map and of fights, so the game may do it otherwise: {}", few(&ops)));
        }
        if !host.problems.is_empty() {
            self.say("Problems while running:");
            for p in &host.problems {
                let times = if p.count > 1 { format!(" ({} times)", p.count) } else { String::new() };
                self.say(format!("  {}: {}{times}", p.record, p.message));
            }
        }
        for (missed, said) in [(&host.unmodelled, "Not known to play (skipped; a condition counts as false), so only the game can show it:"), (&host.recorded, "Run, but without its effect here, so only the game can show it:")] {
            if !missed.is_empty() {
                self.say(said);
            }
            for (op, ways) in missed {
                let records: BTreeSet<&str> = ways.iter().filter_map(|way| way.last()).map(String::as_str).collect();
                let more = if records.len() > 1 { format!(" and {} more", records.len() - 1) } else { String::new() };
                self.say(format!("  {op}: in {}{more}", records.first().unwrap_or(&"typed command")));
            }
        }
    }

    /// Carries out one typed line. `Err` is a message for the user; `Ok(false)` ends the game.
    fn command(&mut self, line: &str) -> Result<bool, String> {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            return Ok(true);
        }
        let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let (word, rest) = (word.to_lowercase(), rest.trim());
        if word == "expect" {
            return self.expect(rest).map(|()| true);
        }
        if !matches!(word.as_str(), "save") {
            self.heard.clear();
        }
        if let Ok(choice) = word.parse::<usize>() {
            return self.pick(choice).map(|()| true);
        }
        match word.as_str() {
            "help" | "?" => self.say(HELP),
            "quit" | "exit" | "q" => return Ok(false),
            "camp" => {
                let id = self.world.find("mnu_camp", &["menus"])?.1;
                self.open(id as usize, 0);
                self.rest();
            }
            "menu" => {
                let id = self.world.find(rest, &["menus"])?.1;
                self.open(id as usize, 0);
                self.rest();
            }
            "pick" | "choose" | "say" => {
                let choice = self.the_option(rest.trim_matches('"'))?;
                self.pick(choice)?;
            }
            "put" => {
                let (which, value) = rest.split_once(char::is_whitespace).ok_or("say: put 2 40, or put 3 Some words")?;
                let choice = number(which).and_then(|n| usize::try_from(n).ok()).ok_or("say the number it has on the screen: put 2 40")?;
                self.touch(choice, Some(value.trim().trim_matches('"')))?;
            }
            "look" => match self.now.screen.clone() {
                Screen::Menu { .. } | Screen::Drawn { .. } => {
                    let face = Rc::clone(&self.now.face);
                    self.say(face);
                }
                Screen::Talk { options, .. } => {
                    for (n, (_, _, text)) in options.iter().enumerate() {
                        self.say(format!(" {}. {text}", n + 1));
                    }
                }
                Screen::Scene { .. } => {
                    self.enter()?;
                    let line = self.standing();
                    self.say(line);
                }
                Screen::Map => self.say("You are on the map."),
            },
            "talk" => {
                let (who, state) = rest.rsplit_once(" from ").unwrap_or((rest, "start"));
                let who = who.trim_start_matches("to ");
                let here = self.of_this_town(who);
                let who = here.as_deref().unwrap_or(who);
                let (id, n) = self.party(who).map_or_else(|| self.world.find(who, &["troops", "parties"]), |party| Ok(("p_".to_owned(), party)))?;
                let mut troop = n;
                if id.starts_with("p_") {
                    let first = self.now.vm.party_member_stacks.get(&n).and_then(|s| s.first()).map(|s| s.troop);
                    troop = first.ok_or_else(|| format!("nobody is in {who}"))?;
                    self.vm().v09.encountered_party = n;
                }
                let menu = if let Screen::Menu { id, .. } = self.now.screen { Some(id) } else { None };
                self.talk(troop, state.trim(), menu, 0);
                self.rest();
            }
            "bye" if matches!(self.now.screen, Screen::Talk { .. }) => {
                self.listen();
                self.speak("close_window", None, 0);
            }
            "wait" => {
                if matches!(self.now.screen, Screen::Scene { .. }) && rest.split_whitespace().last().is_some_and(|unit| unit.starts_with("sec")) {
                    return self.in_scene("wait", rest).map(|()| true);
                }
                let mut words = rest.split_whitespace();
                let amount = words.next().and_then(number).filter(|n| (1..=100_000).contains(n)).ok_or("say: wait 3 days, or wait 5 hours")?;
                let unit = words.next().unwrap_or("hours");
                if unit.starts_with("sec") {
                    return self.watch(amount).map(|()| true);
                }
                if !matches!(self.now.screen, Screen::Map) {
                    self.say("(you go back to the map first)");
                    self.now.screen = Screen::Map;
                    self.clear_fight();
                }
                self.wait(if unit.starts_with('d') { amount * 24 } else { amount });
            }
            "go" => {
                let place = rest.trim_start_matches("to ");
                let id = self.party(place).map_or_else(|| self.world.find(place, &["parties"]).map(|(_, id)| id), Ok)?;
                self.go(id);
            }
            "peace" => {
                self.now.road.peace = match rest {
                    "on" | "" => true,
                    "off" => false,
                    _ => return Err("say: peace on, or peace off".to_owned()),
                };
                self.say(if self.now.road.peace { "Nobody hunts anybody on the map now." } else { "Parties hunt their enemies again." });
            }
            "ride" => {
                let place = rest.trim_start_matches("to ");
                let id = self.party(place).map_or_else(|| self.world.find(place, &["parties"]).map(|(_, id)| id), Ok)?;
                self.ride_to(id);
            }
            "press" | "hold" | "release" | "fight" | "hit" | "answer" => self.in_scene(&word, rest)?,
            "win" | "lose" => self.finish(&word)?,
            "leave" => match self.now.screen {
                Screen::Scene { .. } => self.finish("leave")?,
                Screen::Drawn { .. } => self.shut(),
                _ => {
                    self.now.screen = Screen::Map;
                    self.say("(back on the map)");
                }
            },
            "run" => {
                let mut words = rest.split_whitespace();
                let name = words.next().unwrap_or_default();
                let (id, _) = self.world.find(name, &["scripts"])?;
                let bare = |name: &str| name.trim_start_matches("script_").chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_lowercase();
                // one that only begins like it is another procedure
                if bare(&id) != bare(name) && uw_core::native::text_answer(id.trim_start_matches("script_")).is_none_or(|(own, _)| bare(own) != bare(name)) {
                    return Err(format!("there is no procedure `{name}`; did you mean `{}`?", uw_core::pascal::camel(id.trim_start_matches("script_"), true)));
                }
                let params = words.map(|w| self.operand(w)).collect::<Result<Vec<_>, _>>()?;
                self.listen();
                let held = self.call(id.trim_start_matches("script_"), &params);
                let vm = &self.now.vm;
                let line = format!("({}; reg0 = {}, reg1 = {})", if held { "done" } else { "a condition failed" }, vm.regs[0], vm.regs[1]);
                self.say(line);
                self.follow(None, false, 0);
                self.rest();
            }
            "do" => {
                let mut words = rest.split_whitespace();
                let name = words.next().unwrap_or_default();
                if self.world.atlas.op(name).is_none() {
                    return Err(format!("no operation called '{name}'"));
                }
                let args = words.map(|w| match w {
                    w if w.starts_with('$') => Ok(Arg::Global(w.to_owned())),
                    w if w.starts_with(':') => Ok(Arg::Local(w.to_owned())),
                    w => match w.strip_prefix("reg").and_then(|n| n.parse::<u8>().ok()).filter(|n| *n < 128) {
                        Some(n) => Ok(Arg::Reg(n)),
                        None => self.operand(w).map(Arg::Int),
                    },
                });
                let op = Op::new(name, args.collect::<Result<Vec<_>, String>>()?);
                self.listen();
                let held = self.run_with("typed command", |vm| vm.run_ops(&[op]));
                self.say(if held { "(done)" } else { "(no: the condition failed)" });
                self.follow(None, false, 0);
            }
            "see" => self.see(rest)?,
            "find" => {
                let word = plain(rest);
                let world = Rc::clone(&self.world);
                for (table, list) in &world.names {
                    let found: Vec<&str> = list.iter().filter(|id| world.matches(id, &word)).take(12).map(|id| world.name(id)).collect();
                    if !found.is_empty() {
                        self.say(format!("{table}: {}", found.join(", ")));
                    }
                }
            }
            "set" => {
                let rest = rest.replace('=', " ");
                // a name in the game may be of two words: `set letterTo New Rivacheg`
                let first = rest.trim().split_once(char::is_whitespace).filter(|(word, _)| self.own_var(word).is_some());
                let (thing, value) = first.or_else(|| rest.trim().rsplit_once(char::is_whitespace)).ok_or("say: set gold 500, or set $name 1")?;
                let (thing, value) = (thing.trim(), self.operand(value.trim())?);
                if thing == "gold" {
                    self.vm().troop_gold.insert(0, value);
                } else if let Some((_, slot, thing)) = self.own_var(thing).cloned() {
                    self.vm().set_slot(SlotSpace::Troop, 0, slot, value + i64::from(thing));
                } else {
                    let name = self.global_name(thing).ok_or_else(|| format!("no global called '{thing}'; write it as ${thing}"))?;
                    self.vm().set_global(&name, value);
                }
                self.now.seen.gold = self.now.vm.troop_gold.get(&0).copied().unwrap_or(0);
                self.say(format!("{thing} = {value}"));
            }
            "problems" => self.problems(rest.trim() == "all"),
            "save" => {
                self.saved = Some(self.now.clone());
                self.say("(saved)");
            }
            "load" => {
                self.now = self.saved.clone().ok_or("nothing is saved yet")?;
                self.say("(loaded)");
            }
            "bye" => return Err("nobody is talking to you".to_owned()),
            _ => return Err(format!("I don't know '{word}'; type help")),
        }
        Ok(true)
    }
}

fn line_name(index: usize, line: &Line) -> String {
    format!("dialog line {index} ({} -> {})", line.state, line.to)
}

struct Args {
    dir: PathBuf,
    script: Option<PathBuf>,
    seed: i64,
    strict: bool,
    atlas: Option<PathBuf>,
}

fn parse_args(args: &[String]) -> Result<Args, String> {
    let mut parsed = Args { dir: PathBuf::from("."), script: None, seed: 1, strict: false, atlas: None };
    let mut folder = false;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = || it.next().cloned().ok_or_else(|| format!("{arg} needs a value\n{USAGE}"));
        match arg.as_str() {
            "--script" => parsed.script = Some(value()?.into()),
            "--atlas" => parsed.atlas = Some(value()?.into()),
            "--seed" => parsed.seed = value()?.parse().map_err(|_| format!("--seed needs a number\n{USAGE}"))?,
            "--strict" => parsed.strict = true,
            other if !other.starts_with('-') && !folder => {
                parsed.dir = other.into();
                folder = true;
            }
            other => return Err(format!("unknown argument `{other}`\n{USAGE}")),
        }
    }
    Ok(parsed)
}

struct Tables {
    records: BTreeMap<String, Vec<Json>>,
    /// Where each record is written.
    places: Vec<Place>,
    /// The mod's own variables, see `World::vars`.
    vars: Vec<(String, i64, bool)>,
}

/// The project's final tables, with its `owner` and `lord` lines applied as the build applies them.
fn project(dir: &Path, atlas: Option<PathBuf>) -> Result<(Atlas, Tables), String> {
    use crate::build_project::{load_records_with_owners_names_and_lords, project_atlas, LoadFailure};
    let (atlas, schemas) = project_atlas(dir, atlas)?;
    let loaded = load_records_with_owners_names_and_lords(dir, &atlas, &schemas);
    let (mut records, owners, _, lords, report) = loaded.map_err(|failure| match failure {
        LoadFailure::Words(message) => message,
        LoadFailure::Records(lines) => crate::mistakes::shown(&lines).join("\n  "),
    })?;
    uw_decomp::project::apply_owners(&atlas, &mut records, &owners).map_err(|e| e.join("\n  "))?;
    uw_decomp::project::apply_lords(&atlas, &mut records, &owners, &lords).map_err(|e| e.join("\n  "))?;
    Ok((atlas, Tables { records, places: report.places, vars: report.vars }))
}

/// A game that has just begun.
fn begin(world: World, vm: Vm, quiet: bool) -> Play {
    begin_for(None, world, vm, quiet)
}

fn begin_for(theirs: Option<Theirs>, world: World, vm: Vm, quiet: bool) -> Play {
    let mut play = Play::new(world, vm);
    play.quiet = quiet;
    let records = theirs.as_ref().map(|theirs| theirs.records.clone());
    play.theirs = theirs;
    play.keep_drawn(records.as_ref());
    play.listen();
    play.call("game_start", &[]);
    play.follow(None, false, 0);
    play
}

/// `uw play [folder]`.
pub fn cmd(args: &[String]) -> ExitCode {
    uw_sim::with_big_stack(|| cmd_here(args))
}

fn cmd_here(args: &[String]) -> ExitCode {
    let args = match parse_args(args) {
        Ok(args) => args,
        Err(message) => return crate::fail(&message),
    };
    let script = match args.script.as_ref().map(std::fs::read_to_string).transpose() {
        Ok(script) => script,
        Err(error) => return crate::fail(&format!("cannot read the script: {error}")),
    };
    let started = std::time::Instant::now();
    let (atlas, Tables { records, vars, .. }) = match project(&args.dir, args.atlas) {
        Ok(found) => found,
        Err(message) => return crate::fail(&message),
    };
    uw_atlas::pace::mark("the tables are final");
    let mut theirs = Theirs { records: robot::Mine::of(&atlas, &records).records, old: BTreeSet::new(), missed: BTreeSet::new() };
    if theirs.records.contains("script_game_start") {
        // what the game's own part of it does wrong, it does without the mod too
        let (place, name) = (crate::kept::of_the_game(&args.dir), format!("begun-{}.json", args.seed));
        if let Some((missed, old)) = place.as_ref().and_then(|place| place.last(&name)) {
            (theirs.missed, theirs.old) = (missed, old);
        } else {
            let (world, vm) = load(atlas.clone(), &robot::game(&atlas), args.seed, false);
            if let Some(game) = begin(world, vm, true).now.vm.host {
                theirs.missed = game.unmodelled.values().chain(game.recorded.values()).flatten().cloned().collect();
                theirs.old = game.problems.into_iter().map(|p| (p.record, p.message)).collect();
            }
            if let Some(place) = place {
                place.keep(&name, &(&theirs.missed, &theirs.old));
            }
        }
    }
    uw_atlas::pace::mark("what the game does by itself is known");
    let (mut world, vm) = load(atlas, &records, args.seed, args.strict);
    world.vars = vars;
    uw_atlas::pace::mark("the world is there");
    println!("Loaded {} in {:.1} s.", args.dir.display(), started.elapsed().as_secs_f64());
    let begun = std::time::Instant::now();
    let mut play = begin_for(Some(theirs), world, vm, false);
    uw_atlas::pace::mark("the game has begun");
    println!("New game started ({:.1} s). Type help for the commands.", begun.elapsed().as_secs_f64());

    let typed = script.is_none() && std::io::stdin().is_terminal();
    let mut lines: Box<dyn Iterator<Item = String>> = match &script {
        Some(text) => Box::new(text.lines().map(str::to_owned)),
        None => Box::new(std::io::stdin().lock().lines().map_while(Result::ok)),
    };
    let (mut failed, mut undone, mut checked, mut number) = (0, 0, 0, 0);
    while play.stopped.is_none() {
        if typed {
            print!("> ");
            let _ = std::io::stdout().flush();
        }
        let Some(line) = lines.next() else { break };
        number += 1;
        if !typed && !line.trim().is_empty() {
            println!("> {}", line.trim());
        }
        let test = line.trim_start().to_lowercase().starts_with("expect");
        checked += usize::from(test);
        match play.command(&line) {
            Ok(true) => {}
            Ok(false) => break,
            Err(message) => {
                println!("{}{message}", if typed { String::new() } else { format!("line {number}: ") });
                // in a written test a command that cannot be done is a failure too
                failed += usize::from(!typed && test);
                undone += usize::from(!typed && !test);
            }
        }
    }
    play.problems(false);
    if checked > 0 || undone > 0 {
        println!("{checked} expectations, {failed} failed{}", if undone > 0 { format!("; {undone} commands could not be done") } else { String::new() });
    }
    if let Some(message) = play.stopped {
        return crate::fail(&message);
    }
    if failed + undone > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use serde_json::json;

    /// A small invented module: one menu, one person, one map trigger, one mission.
    pub(super) fn module() -> (Atlas, BTreeMap<String, Vec<Json>>) {
        let op = |name: &str, code: u64, can_fail: bool| json!({"name": name, "code": code, "line": 1, "signature": "", "lhs": false, "can_fail": can_fail, "global_lhs": false});
        let table = |tag: Option<&str>| json!({"module": "", "var": "", "id_file": null, "id_prefix": tag.map(|t| format!("{t}_")), "ref_tag": tag, "entries": []});
        let atlas = json!({
            "schema": 1, "kit_hash": null, "hooks": [], "ranges": [], "globals": [],
            "constants": [{"name": "slot_test_debt", "value": 7, "module": "module_constants", "line": 1}],
            "ops": [
                op("call_script", 1, false), op("try_end", 3, false), op("try_begin", 4, false), op("else_try", 5, false),
                op("ge", 30, true), op("eq", 31, true), op("display_message", 1106, false), op("troop_add_gold", 1528, false),
                op("troop_remove_gold", 1529, false), op("store_troop_gold", 2149, false), op("jump_to_menu", 2060, false),
                op("change_screen_return", 2040, false), op("change_screen_mission", 2048, false), op("set_jump_mission", 1911, false),
                op("assign", 2133, false), op("store_add", 2120, false), op("start_quest", 1280, false),
                op("all_enemies_defeated", 1003, true), op("str_store_troop_name", 2322, false), op("start_map_conversation", 1025, false),
                op("troop_add_items", 1535, false), op("strange_operation", 9999, false), op("strange_condition", 9998, true), op("store_div", 2123, false),
                op("store_script_param", 23, false), op("rest_for_hours", 1030, false), op("troop_equip_items", 1726, false),
            ],
            "tables": {
                "troops": table(Some("trp")), "menus": table(Some("mnu")), "scripts": table(Some("script")), "strings": table(Some("str")),
                "quests": table(Some("qst")), "dialogs": table(None), "simple_triggers": table(None), "triggers": table(None),
                "items": table(Some("itm")), "mission_templates": table(Some("mt")), "factions": table(Some("fac")), "parties": table(Some("p")),
            },
        });
        let atlas = Atlas::from_str(&atlas.to_string()).unwrap();
        let neg = NEG;
        let records = json!({
            "troops": [
                ["player", "Player", "Players", 16, 0, 0, "fac_ours", [], 0, 0, 0],
                ["lender", "Old Lender", "Lenders", 16, 0, 0, "fac_ours", [], 0, 0, 0],
            ],
            "factions": [["ours", "Ours", 0, 0.9, [["theirs", -0.25]], []], ["theirs", "Theirs", 0, 0.9, [], []]],
            "parties": [
                ["main_party", "Main Party", 0, 0, 0, "fac_ours", 0, 0, 0, [1, 2], [["trp_player", 1, 0]]],
                ["hut", "The Hut", 0, 0, 0, "fac_ours", 0, 0, 0, [3, 4.5], [["trp_lender", 1, 0]]],
            ],
            "items": [["bread", "Bread", [], 0, 0, 10, 0, 0]],
            "strings": [["welcome", "Welcome, {playername}!"]],
            "quests": [["pay_back", "Pay {s1} back", 0, ""]],
            "scripts": [
                ["game_start", [[1528, "trp_player", 100], [1106, "str_welcome"], [9999], [2133, "$ready", 1]]],
                ["game_event_party_encounter", [[23, "$met", 1], [2060, "mnu_hut"]]],
                ["loop", [[1, "script_loop"]]],
                ["half", [[2123, "$x", 5, 0], [2133, "$after", 1]]],
            ],
            "menus": [["hut", 0, "You have {reg5?{reg5} coins:nothing}.", "none", [[2149, 72057594037927941_u64, "trp_player"]], [
                ["rob", [[9998]], "Hidden: unmodelled condition", []],
                ["never", [[neg | 30, 1, 0]], "Hidden: false", []],
                ["fight", [], "Fight!", [[1911, "mt_yard"], [2048]]],
                ["nap", [], "Sleep", [[1030, 5, 5, 0], [2040]]],
                ["talk", [], "Talk", [[1025, "trp_lender"]]],
                ["leave", [], "Leave", [[2040]]],
            ]]],
            "dialogs": [
                [4095, "start", [[31, "$owes", 1]], "Pay me!", "close_window", []],
                [1, "start", [], "Coins, {sir/madam}?", "ask", []],
                [69631, "ask", [], "Yes.", "close_window", [[1528, "trp_player", 50], [2322, 1, "trp_lender"], [1280, "qst_pay_back"], [2133, "$owes", 1]]],
                [69631, "ask", [], "No.", "close_window", []],
            ],
            "simple_triggers": [[24.0, [[2120, "$days", "$days", 1]]]],
            "triggers": [[1.0, 2.0, ONCE, [], [[1106, "@Once"], [2120, "$once", "$once", 1]]]],
            "mission_templates": [["yard", 0, 0, "", [], [
                [0, 0, ONCE, [[1003]], [[2133, "$won", 1], [2040]]],
            ]]],
        });
        (atlas, serde_json::from_value(records).unwrap())
    }

    fn game(strict: bool) -> Play {
        let (atlas, records) = module();
        let (mut world, vm) = load(atlas, &records, 1, strict);
        world.vars = vec![("letter_to".to_owned(), 1301, true), ("pay".to_owned(), 1302, false)];
        let mut play = Play::new(world, vm);
        play.quiet = true;
        play.listen();
        play.call("game_start", &[]);
        play
    }

    fn all(play: &mut Play, commands: &[&str]) {
        for command in commands {
            if let Err(message) = play.command(command) {
                panic!("{command}: {message}");
            }
        }
    }

    #[test]
    fn a_new_game_runs_game_start_and_goes_on_past_an_unknown_operation() {
        let mut play = game(false);
        assert!(play.heard.contains("Welcome, Player!"), "{}", play.heard);
        all(&mut play, &["expect gold = 100", "expect $ready = 1", "expect relation theirs and ours = -25"]);
        let host = play.now.vm.host.clone().unwrap();
        assert!(host.unmodelled["strange_operation"].iter().any(|way| way.last().is_some_and(|record| record == "script_game_start")));
        let strict = game(true);
        assert!(strict.stopped.is_some_and(|m| m.contains("strange_operation")));
    }

    #[test]
    fn the_mods_own_variables_are_asked_and_set_by_name() {
        let mut play = game(false);
        all(&mut play, &["set letterTo The Hut", "expect letterTo = The Hut", "expect $letter_to = The Hut", "set pay 40", "expect pay > 39"]);
        // a thing is kept as its number + 1, so that nothing is 0
        let hut = play.world.find("The Hut", &["parties"]).unwrap().1;
        assert_eq!(play.now.vm.slot(SlotSpace::Troop, 0, 1301), hut + 1);
        assert_eq!(play.now.vm.slot(SlotSpace::Troop, 0, 1302), 40);
        all(&mut play, &["go letterTo", "expect menu = hut"]);
    }

    #[test]
    fn a_menu_shows_the_options_that_hold_and_follows_the_picked_one() {
        let mut play = game(false);
        all(&mut play, &[
            "go The Hut", "expect menu = hut", "expect $met = 1", "expect text \"You have 100 coins.\"",
            "expect option Fight", "expect no option Hidden", "1", "win", "expect $won = 1", "expect menu = none",
        ]);
        all(&mut play, &["menu hut", "pick sleep", "expect hours = 5", "expect $once = 1"]);
        assert!(play.command("7").is_err());
    }

    #[test]
    fn an_option_that_rests_lets_the_hours_pass_and_the_menu_comes_back() {
        let (atlas, mut records) = module();
        let options = records.get_mut("menus").unwrap()[0][5].as_array_mut().unwrap();
        options.push(json!(["doze", [], "Doze", [[1030, 30, 5, 0]]]));
        // somebody comes to talk after a day
        records.get_mut("simple_triggers").unwrap().push(json!([40.0, [[1025, "trp_lender"]]]));
        records.get_mut("dialogs").unwrap().push(json!([1, "event_triggered", [], "Wake up!", "ask", []]));
        let (world, vm) = load(atlas, &records, 1, false);
        let mut play = Play::new(world, vm);
        play.quiet = true;
        all(&mut play, &["menu hut", "pick doze", "expect hours = 30", "expect $days = 1", "expect menu = hut", "expect text \"Doze\""]);
        // what opens meanwhile stays open, and the clock stops there
        all(&mut play, &["pick doze", "expect hours = 40", "expect menu = none", "expect text \"Wake up!\"", "expect text \"stopped after 10 of 30 hours\""]);
    }

    #[test]
    fn a_stack_counts_and_names_are_understood_as_the_mod_writes_them() {
        let mut play = game(false);
        all(&mut play, &["expect item Bread = 0", "do troop_add_items player bread 5", "expect item Bread = 5"]);
        play.world = {
            let (mut atlas, records) = module();
            atlas.set_game_names(&[("king_of_huts".to_owned(), "trp_lender".to_owned())]);
            Rc::new(load(atlas, &records, 1, false).0)
        };
        all(&mut play, &["talk KingOfHuts", "expect text \"Coins, sir?\""]);
    }

    #[test]
    fn a_conversation_runs_the_chosen_answer() {
        let mut play = game(false);
        all(&mut play, &["talk lender", "bye"]);
        all(&mut play, &["talk Old Lender", "expect text \"Coins, sir?\"", "1", "expect gold = 150", "expect quest pay_back = 1"]);
        assert!(play.heard.contains("Pay Old Lender back"), "{}", play.heard);
        all(&mut play, &["talk hut", "expect text \"Pay me!\""]);
        // from a menu's own block the same person is found, and the menu comes back afterwards
        all(&mut play, &["menu hut", "pick talk", "expect menu = hut"]);
    }

    #[test]
    fn a_screen_of_the_mod_is_read_and_clicked() {
        let (atlas, mut records) = module();
        let mut atlas: Json = serde_json::to_value(&atlas).unwrap();
        for (name, code) in [("start_presentation", 900), ("presentation_set_duration", 902), ("create_text_overlay", 910), ("create_button_overlay", 912), ("create_slider_overlay", 914), ("overlay_set_position", 926), ("position_set_y", 727), ("store_trigger_param_1", 2071), ("store_trigger_param_2", 2072), ("overlay_set_text", 920)] {
            atlas["ops"].as_array_mut().unwrap().push(json!({"name": name, "code": code, "line": 1, "signature": "", "lhs": false, "can_fail": false, "global_lhs": false}));
        }
        atlas["tables"]["presentations"] = json!({"module": "", "var": "", "id_file": null, "id_prefix": "prsnt_", "ref_tag": "prsnt", "entries": []});
        let atlas = Atlas::from_str(&atlas.to_string()).unwrap();
        let book = json!(["bank_book", 0, 0, [
            [-60.0, [[902, 9999], [910, "$words", "@Coins: {reg5}"], [912, "$pay", "@Pay"], [912, "$shut", "@Shut"], [914, "$much", 0, 50]]],
            [-61.0, [[2149, 72057594037927941_u64, "trp_player"], [920, "$words", "@Coins: {reg5}"]]],
            [-62.0, [[2071, ":it"], [2072, ":value"], [4, 0], [31, ":it", "$pay"], [1528, "trp_player", 5], [5], [31, ":it", "$much"], [2133, "$chosen", ":value"], [5], [31, ":it", "$shut"], [902, 0], [3, 0]]],
        ]]);
        records.insert("presentations".to_owned(), vec![book]);
        records.get_mut("menus").unwrap()[0][5].as_array_mut().unwrap().push(json!(["book", [], "Book", [[900, "prsnt_bank_book"]]]));
        let (world, vm) = load(atlas, &records, 1, false);
        let theirs = Theirs { records: BTreeSet::from(["prsnt_bank_book".to_owned()]), old: BTreeSet::new(), missed: BTreeSet::new() };
        let mut play = begin_for(Some(theirs), world, vm, true);
        all(&mut play, &["menu hut", "pick book", "expect text \"== BankBook ==\"", "expect menu = BankBook", "expect menu = bank_book", "pick pay", "expect gold = 105", "expect text \"Coins: 105\"", "put 3 40", "expect $chosen = 40"]);
        assert!(play.command("put 3 60").unwrap_err().contains("from 0 to 50"));
        assert!(play.command("expect menu != BankBook").is_err());
        all(&mut play, &["pick shut", "expect menu = hut", "expect menu != BankBook", "pick book", "wait 2 seconds", "leave", "expect menu = hut"]);
    }

    #[test]
    fn a_button_is_found_by_the_line_it_stands_in() {
        let mut play = game(false);
        let part = |of: &str, said: &str| drawn::Part { id: 0, said: said.to_owned(), of: of.to_owned() };
        let parts = vec![
            part("Praven: level 1, iron at 140 denars", "Upgrade (1800)"),
            part("Praven: level 1, iron at 140 denars", "Switch good"),
            part("Pravenhold: level 2", "Upgrade (2400)"),
            part("Suno: level 1, spice at 260 denars", "Upgrade (1800)"),
            part("", "Done"),
        ];
        play.now.screen = Screen::Drawn { parts, back: None };
        assert_eq!(play.the_option("Praven: Upgrade (1800)"), Ok(1));
        assert_eq!(play.the_option("suno: upgrade"), Ok(4));
        assert_eq!(play.the_option("Praven: level 1, iron at 140 denars: Switch good"), Ok(2));
        assert_eq!(play.the_option("Done"), Ok(5));
        let message = play.the_option("Upgrade (1800)").unwrap_err();
        assert!(message.contains("fits 2 things") && message.contains("1. Praven: level 1") && message.contains("4. Suno: level 1"), "{message}");
        // whether there is one at all is another question
        assert!(play.option("Upgrade (1800)").is_ok());
        assert!(play.the_option("Pra: Upgrade").unwrap_err().contains("no option says"));
    }

    #[test]
    fn days_fire_triggers_at_their_interval_and_a_save_brings_everything_back() {
        let mut play = game(false);
        all(&mut play, &["save", "wait 3 days", "expect $days = 3", "expect $once = 1", "expect day = 4"]);
        all(&mut play, &["load", "expect $days = 0", "expect hours = 0", "wait 2 hours", "expect $once = 0", "wait 1 hour", "expect $once = 1"]);
    }

    #[test]
    fn a_level_is_read_below_the_bits_above_it() {
        // `str_7|agi_5|int_4|cha_4|level(28)` of the kit
        let packed: Json = serde_json::from_str("365375409417796321281155824044914406892251645191").unwrap();
        assert_eq!((big(Some(&packed)) >> 32) & 0xff, 28);
        assert_eq!(big(Some(&json!(-1))), u128::MAX);
    }

    #[test]
    fn a_broken_script_is_named_and_a_failed_expectation_is_an_error() {
        let mut play = game(false);
        all(&mut play, &["run half", "expect $after = 1", "run loop", "do troop_add_gold player 5", "expect gold = 105"]);
        let problems = play.now.vm.host.clone().unwrap().problems;
        assert!(problems.iter().any(|p| p.record == "script_half" && p.message.contains("division by zero")), "{problems:?}");
        assert!(problems.iter().any(|p| p.record == "script_loop"), "{problems:?}");
        let message = play.command("expect gold = 1").unwrap_err();
        assert!(message.contains("gold is 105"), "{message}");
        assert!(play.command("expect text nonsense").is_err());
        assert!(play.command("see nobody").is_err());
    }
}
