//! The host side of a loaded game world (`uw play`): what a [`Vm`] needs to run a whole module instead
//! of one written scenario.
//!
//! Without a [`Host`] nothing changes: every error stops the run, as the compiler tests want. With one, an
//! operation the simulator cannot carry out is written down (once per operation, message and record) and the
//! block goes on, the way the game goes on after a script error; [`Host::strict`] turns that off.

use std::collections::{BTreeMap, BTreeSet};

use crate::ready::{Arg, Locals, Op};
use crate::{PartyStack, SimError, Vm};

/// A party template as `spawn_around_party` / `party_add_template` use it.
#[derive(Debug, Clone, Default)]
pub struct PartyTemplate {
    pub name: String,
    pub flags: i64,
    pub faction: i64,
    /// `(troop, least, most, is a prisoner)`
    /// Courage in the lowest four bits, aggressiveness in the next four.
    pub personality: i64,
    pub stacks: Vec<(i64, i64, i64, bool)>,
}

/// One thing that went wrong while the module ran, with how often it did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// The record whose operations were running (`script_x`, `menu_y`, ...).
    pub record: String,
    pub message: String,
    pub count: usize,
    /// How it got there the first time: the record that began, then every script called from there.
    pub path: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Host {
    /// Stop at the first problem instead of going on.
    pub strict: bool,
    /// The string table (`str_*`) and the quick strings handed to scripts as values.
    pub game_strings: std::sync::Arc<BTreeMap<i64, String>>,
    /// Operations that are conditions; an unmodelled one counts as false.
    pub conditions: std::sync::Arc<BTreeSet<String>>,
    /// Script id -> bare script name, for calls through a variable.
    pub script_names: std::sync::Arc<BTreeMap<i64, String>>,
    pub templates: std::sync::Arc<BTreeMap<i64, PartyTemplate>>,
    /// The records whose operations are running now, innermost last.
    pub context: Vec<String>,
    /// Operations the simulator does not know -> the records that used them, each with what called it.
    pub unmodelled: Missed,
    /// Operations that were only written down ([`RECORDED_ONLY`]) -> the same.
    pub recorded: Missed,
    /// Operations that work on a rough model ([`crate::fidelity`]) -> the same.
    pub rough: Missed,
    pub problems: Vec<Problem>,
    /// Set by a test of the module.
    pub watch: Option<std::sync::Arc<crate::watch::Watch>>,
}

/// An operation whose effect is missing here -> the ways it was run: the record that began, then every script called.
pub type Missed = BTreeMap<String, BTreeSet<Vec<String>>>;

/// Operations the simulator accepts but only writes down: their effect on the game is missing, so a player of
/// `uw play` has to be told.
pub const RECORDED_ONLY: &[&str] = &[
    "troop_add_merchandise",
    "troop_add_merchandise_with_faction",
    "troop_equip_items",
    "troop_loot_troop",
    "party_join",
    "party_join_as_prisoner",
    "troop_join",
    "troop_join_as_prisoner",
    "party_upgrade_with_xp",
];

/// Where an operation takes a string id. A number there is a string of the table (or a string register), not a value.
pub(crate) fn string_position(op: &str) -> Option<usize> {
    Some(match op {
        "str_store_string" | "troop_set_name" | "troop_set_plural_name" | "party_set_name" | "party_set_extra_text"
        | "faction_set_name" | "class_set_name" | "create_text_overlay" | "create_button_overlay"
        | "create_game_button_overlay" | "create_in_game_button_overlay" | "overlay_set_text" | "overlay_add_item"
        | "overlay_set_tooltip" | "talk_info_set_line" | "setup_quest_giver" => 1,
        "display_message" | "display_log_message" | "display_debug_message" | "dialog_box" | "question_box"
        | "tutorial_box" | "tutorial_message" | "set_tooltip_text" | "context_menu_add_item" | "set_result_string"
        | "send_message_to_url" => 0,
        _ => return None,
    })
}

/// Whether argument `index` of `op` is a string id.
pub fn takes_string(op: &str, index: usize) -> bool {
    string_position(op) == Some(index)
}

impl Host {
    fn record(&self) -> String {
        self.context.last().cloned().unwrap_or_else(|| "typed command".to_owned())
    }

    /// Writes down that `op` had no effect here.
    pub(crate) fn missed(&mut self, op: &str, known: bool) {
        let ways = if known { &mut self.recorded } else { &mut self.unmodelled };
        Host::write_down(ways, op, &self.context);
    }

    pub(crate) fn roughly(&mut self, op: &str) {
        Host::write_down(&mut self.rough, op, &self.context);
    }

    fn write_down(ways: &mut Missed, op: &str, context: &Vec<String>) {
        if !ways.contains_key(op) {
            ways.insert(op.to_owned(), BTreeSet::new());
        }
        if let Some(ways) = ways.get_mut(op).filter(|ways| !ways.contains(context)) {
            ways.insert(context.clone());
        }
    }

    /// Writes down a problem, or counts it when the same record already had it.
    pub fn problem(&mut self, message: impl Into<String>) {
        let (record, message) = (self.record(), message.into());
        match self.problems.iter_mut().find(|p| p.record == record && p.message == message) {
            Some(known) => known.count += 1,
            None => self.problems.push(Problem { record, message, count: 1, path: self.context.clone() }),
        }
    }
}

impl Vm {
    /// The operation with a string id held in a variable replaced by its text; `None` when nothing changes.
    ///
    /// Assumption: a bare number under 128 is a string register (`s5` is the number 5 in the kit), a value in a
    /// variable is a string id. The engine tells them apart by the tag bits a value loses here.
    pub(crate) fn host_text(&self, op: &Op, index: usize, locals: &Locals) -> Option<Op> {
        let host = self.host.as_ref()?;
        let id = match op.args.get(index)? {
            Arg::Int(n) => *n,
            Arg::Local(var) => locals[var.place],
            Arg::Global(var) => self.globals.at(var.place),
            Arg::Reg(r) => self.regs.get(*r as usize).copied().unwrap_or(0),
            _ => return None,
        };
        let literal = matches!(op.args[index], Arg::Int(_));
        let arg = match host.game_strings.get(&id) {
            _ if literal && (0..128).contains(&id) => Arg::Name(format!("s{id}")),
            Some(text) => Arg::Text(text.clone()),
            None => Arg::Text(format!("<no string {id}>")),
        };
        let mut changed = op.clone();
        changed.args[index] = arg;
        Some(changed)
    }

    /// Writes down the operands of `op` that name something that is not there.
    pub(crate) fn host_watch(&mut self, op: &Op, locals: &Locals) {
        let Some(watch) = self.host.as_ref().and_then(|host| host.watch.as_ref()) else { return };
        if watch.wants(op).is_empty() {
            return;
        }
        let watch = std::sync::Arc::clone(watch);
        for (index, wanted) in watch.wants(op) {
            let Some(arg) = op.args.get(*index) else { continue };
            let value = self.read_val(locals, arg);
            if let (Some(wrong), Some(host)) = (wanted.wrong(value, &self.parties), self.host.as_mut()) {
                host.problem(format!("'{}' is given {wrong}", op.name));
            }
        }
    }

    /// What a failed operation counts as when the run goes on; the error again when it must stop.
    pub(crate) fn host_recover(&mut self, op: &Op, error: SimError) -> Result<Option<bool>, SimError> {
        let stops = matches!(
            error,
            SimError::StepLimitExceeded(_) | SimError::CallDepthExceeded(_) | SimError::UnbalancedBlock { .. }
        );
        let Some(host) = self.host.as_mut().filter(|host| !host.strict && !stops) else { return Err(error) };
        match error {
            SimError::UnsupportedOp(name) => host.missed(&name, false),
            other => host.problem(other.to_string()),
        }
        Ok((host.conditions.contains(&op.name) || op.neg || op.this_or_next).then_some(false))
    }

    /// Adds a template's troops to `party`, each stack with a random size between its least and most.
    pub(crate) fn host_add_template(&mut self, party: i64, template: i64) {
        let Some(found) = self.host.as_ref().and_then(|host| host.templates.get(&template)).cloned() else { return };
        for (troop, least, most, prisoner) in found.stacks {
            let span = (most - least).max(0) as u64 + 1;
            let count = least + (self.next_rand_u64() % span) as i64;
            if count <= 0 {
                continue;
            }
            let table = if prisoner { &mut self.party_prisoner_stacks } else { &mut self.party_member_stacks };
            let stacks = table.entry(party).or_default();
            match stacks.iter_mut().find(|stack| stack.troop == troop) {
                Some(stack) => stack.count += count,
                None => stacks.push(PartyStack { troop, count, wounded: 0 }),
            }
        }
    }

    /// A blow for each round, each at one of those who still stand in `parent` and the parties with it. The better the
    /// troop the oftener it gets away; three of ten who fall are only wounded, heroes always. All who fall are also
    /// put into `target`. How the game deals these blows is not in the kit: the numbers are a rough model.
    pub(crate) fn host_casualties(&mut self, parent: i64, rounds: i64, target: i64) {
        let with = self.party_attachments.get(&parent).cloned().unwrap_or_default();
        let group: Vec<i64> = std::iter::once(parent).chain(with).collect();
        for _ in 0..rounds.clamp(0, 1000) {
            let fit = |vm: &Self, party: &i64| vm.party_member_stacks.get(party).into_iter().flatten().map(|stack| (stack.count - stack.wounded).max(0)).sum::<i64>();
            let all: i64 = group.iter().map(|party| fit(self, party)).sum();
            if all <= 0 {
                return;
            }
            let mut at = (self.next_rand_u64() >> 16) as i64 % all;
            let (luck, fate) = ((self.next_rand_u64() >> 16) as i64 % 100, (self.next_rand_u64() >> 16) as i64 % 10);
            let mut fallen = None;
            'found: for party in &group {
                for stack in self.party_member_stacks.get_mut(party).into_iter().flatten() {
                    let fit = (stack.count - stack.wounded).max(0);
                    if at >= fit {
                        at -= fit;
                        continue;
                    }
                    let hero = stack.troop == 0 || self.hero_troops.contains(&stack.troop);
                    if luck >= 1500 / (15 + self.troop_levels.get(&stack.troop).copied().unwrap_or(1).max(0)) {
                        break 'found;
                    }
                    let wounded = hero || fate < 3;
                    if wounded { stack.wounded += 1 } else { stack.count -= 1 }
                    fallen = Some((stack.troop, wounded));
                    break 'found;
                }
            }
            for party in &group {
                if let Some(stacks) = self.party_member_stacks.get_mut(party) {
                    stacks.retain(|stack| stack.count > 0);
                }
            }
            if let Some((troop, wounded)) = fallen.filter(|_| target >= 0) {
                let stacks = self.party_member_stacks.entry(target).or_default();
                match stacks.iter_mut().find(|stack| stack.troop == troop) {
                    Some(stack) => (stack.count, stack.wounded) = (stack.count + 1, stack.wounded + i64::from(wounded)),
                    None => stacks.push(PartyStack { troop, count: 1, wounded: i64::from(wounded) }),
                }
            }
        }
    }

    /// The troops of `from` and of the parties with it, copied into `dest`, which had others before.
    pub(crate) fn host_collect(&mut self, from: i64, dest: i64) {
        let with = self.party_attachments.get(&from).cloned().unwrap_or_default();
        let mut all: Vec<PartyStack> = Vec::new();
        for stack in std::iter::once(&from).chain(&with).filter_map(|party| self.party_member_stacks.get(party)).flatten() {
            match all.iter_mut().find(|one| one.troop == stack.troop) {
                Some(one) => (one.count, one.wounded) = (one.count + stack.count, one.wounded + stack.wounded),
                None => all.push(*stack),
            }
        }
        self.party_member_stacks.insert(dest, all);
    }

    /// Gives a just spawned party its template's name, faction, flags and troops.
    pub(crate) fn host_fill_party(&mut self, party: i64, template: i64) {
        let Some(found) = self.host.as_ref().and_then(|host| host.templates.get(&template)).cloned() else { return };
        self.party_names.insert(party, found.name);
        let state = self.party_state_mut(party);
        state.faction = found.faction;
        state.flags = found.flags;
        (state.courage, state.aggressiveness) = (found.personality & 0xf, found.personality >> 4 & 0xf);
        self.host_add_template(party, template);
    }
}
