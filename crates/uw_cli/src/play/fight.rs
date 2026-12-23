//! A mission played through as a rough model, so that a mission's own triggers can be tested: `press f`,
//! `wait 5 seconds`, `fight`, `expect health of player > 50`.
//!
//! What follows the kit: which triggers run, when, with which parameters and results (header_triggers.py), who stands
//! at which entry point, on which team and with which override items (header_mission_templates.py).
//!
//! What is only a rough model, and proves nothing about the balance of a fight in the game:
//! - a frame is a twentieth of a second; the ground is flat and empty; entry points stand in a grid 10 m apart,
//!   eight in a row, for the scenes' own files are not read;
//! - hit points are 35 + strength + 2 for each point of ironflesh;
//! - who is alarmed walks to the nearest enemy (5 m a second, 10 on a horse) and strikes as fast as the weapon's
//!   speed rating lets it; a shield stops half of the blows, a weapon a quarter; two shots of five hit;
//! - a blow does 60 to 100 % of the weapon's damage and a fifth of the strength, 8 % more for each point of power
//!   strike, less for armour (half as much less when it pierces or is blunt);
//! - regulars die of a cut and are knocked out by a blunt weapon, heroes are always knocked out.

use super::*;
use uw_sim::AgentState;

/// Thousandths of a second.
const FRAME: i64 = 50;
/// The longest `fight` goes on.
const LONGEST: i64 = 300_000;

/// One line of a mission template's entry points.
pub(super) struct Entry {
    no: i64,
    flags: i64,
    alter: i64,
    ai: i64,
    count: i64,
    items: Vec<i64>,
}

impl Entry {
    pub(super) fn read(fields: &[Json], loader: &Loader) -> Self {
        let given = fields.get(5).and_then(items).into_iter().flatten();
        Entry {
            no: int(fields.first()),
            flags: int(fields.get(1)),
            alter: int(fields.get(2)),
            ai: int(fields.get(3)),
            count: int(fields.get(4)),
            items: given.map(|item| loader.reference(Some(item), "itm_")).collect(),
        }
    }
}

/// A key of the keyboard, or an action of the game (`gk_*`).
type Key = (bool, i64);

#[derive(Clone)]
pub(super) struct Fight {
    mission: usize,
    ms: i64,
    clocks: Vec<Clock>,
    /// Who was on their feet when last looked at.
    up: BTreeSet<i64>,
    /// When somebody can strike again.
    ready: BTreeMap<i64, i64>,
    held: BTreeSet<Key>,
    clicked: BTreeSet<Key>,
    /// Party -> troops that have not come yet.
    waiting: BTreeMap<i64, Vec<(i64, i64)>>,
    ends: Option<i64>,
    /// Whether the player fights too.
    fights: bool,
}

// header_mission_templates.py
const ATTACKERS: i64 = 0x80;
const DEFENDERS: i64 = 0x40;
const VISITORS: i64 = 0x10;
const START_ALARMED: i64 = 0x10;
const BATTLE_MODE: i64 = 2;
const COMMIT_CASUALTIES: i64 = 0x10;
// itp_type_* (header_items.py)
const SHIELD: i64 = 7;

fn melee(kind: i64) -> bool {
    (2..=4).contains(&kind)
}

fn shoots(kind: i64) -> bool {
    matches!(kind, 8 | 9 | 10 | 16 | 17)
}

/// What a bow, a crossbow or a gun needs.
fn ammo_of(kind: i64) -> Option<i64> {
    match kind {
        8 => Some(5),
        9 => Some(6),
        16 | 17 => Some(18),
        _ => None,
    }
}

impl Play {
    fn fight_mut(&mut self) -> &mut Fight {
        self.now.fight.as_mut().expect("a fight is on")
    }

    /// `true` when a scene is open and is played through; begins it when it was not.
    pub(super) fn enter(&mut self) -> Result<(), String> {
        if self.now.fight.is_some() {
            return Ok(());
        }
        let Screen::Scene { mission: Some(mission), .. } = self.now.screen else {
            return Err("no scene is open; a menu, a talk or a battle has to open one first".to_owned());
        };
        let world = Rc::clone(&self.world);
        let template = world.missions.get(mission).ok_or("the scene has no mission")?;
        let clocks = template.triggers.iter().map(|t| Clock { next: if t.check < 0.0 { 0.0 } else { t.check }, due: None }).collect();
        self.now.fight = Some(Fight {
            mission,
            ms: 0,
            clocks,
            up: BTreeSet::new(),
            ready: BTreeMap::new(),
            held: BTreeSet::new(),
            clicked: BTreeSet::new(),
            waiting: BTreeMap::new(),
            ends: None,
            fights: false,
        });
        self.listen();
        if let Some(name) = self.world.names.get("mission_templates").and_then(|names| names.get(mission)).cloned() {
            self.did(&name);
        }
        let vm = self.vm();
        vm.agents.clear();
        vm.agent_states.clear();
        vm.agent_positions.clear();
        vm.mission_all_agents_spawned = false;
        vm.v09.mission_finished = false;
        vm.v09.finish_mission_delay = None;
        vm.v09.main_hero_fallen_flag = false;
        vm.v09.reinforcements.clear();
        vm.v09.blows.clear();
        vm.v09.team_relations.clear();
        vm.v09.players.entry(0).or_default().agent_id = -1;
        vm.v09.next_spawn_agent_id = 1;
        for timer in [&mut vm.mission_timer_a_msec, &mut vm.mission_timer_b_msec, &mut vm.mission_timer_c_msec, &mut vm.mission_clock_ms] {
            *timer = 0;
        }
        // ti_before_mission_start, ti_after_mission_start (header_triggers.py)
        self.event(-19.0, &[0]);
        self.gather();
        for (at, entry) in template.entries.iter().enumerate() {
            let agents = self.arrive(at, entry, entry.count);
            for agent in agents {
                self.met(agent);
            }
        }
        if self.now.vm.v09.players[&0].agent_id < 0 {
            // nobody was placed for the player: the scene's own first entry has them
            let entry = template.entries.iter().find(|entry| entry.no == self.now.vm.v09.jump_entry).or(template.entries.first());
            let spare = Entry { no: 0, flags: 0, alter: 0, ai: 0, count: 1, items: Vec::new() };
            let agent = self.put(0, -1, entry.unwrap_or(&spare), 0);
            self.met(agent);
        }
        self.vm().mission_all_agents_spawned = true;
        self.event(-20.0, &[]);
        self.sides();
        self.notice();
        Ok(())
    }

    /// The parties of a battle, before anybody comes to the field.
    fn gather(&mut self) {
        let vm = &self.now.vm;
        let foe = vm.v09.encountered_party;
        let mut waiting = BTreeMap::new();
        for (side, party) in [(0, 0), (1, foe)] {
            let with = vm.party_attachments.get(&party).cloned().unwrap_or_default();
            let mut all = Vec::new();
            for of in std::iter::once(party).chain(with).filter(|of| *of >= 0) {
                for stack in vm.party_member_stacks.get(&of).into_iter().flatten() {
                    all.extend(std::iter::repeat_n((of, stack.troop), (stack.count - stack.wounded).max(0) as usize));
                }
            }
            all.reverse();
            waiting.insert(side, all);
        }
        self.fight_mut().waiting = waiting;
    }

    /// Up to `most` agents come in at an entry of the template.
    fn arrive(&mut self, at: usize, entry: &Entry, most: i64) -> Vec<i64> {
        let mut who: Vec<(i64, i64)> = Vec::new();
        if entry.flags & (ATTACKERS | DEFENDERS) != 0 {
            let player_attacks = !self.now.vm.v09.encountered_party_attacker;
            let side = i64::from((entry.flags & ATTACKERS != 0) != player_attacks);
            for _ in 0..most {
                let next = self.fight_mut().waiting.get_mut(&side).and_then(Vec::pop);
                who.extend(next);
            }
        } else if entry.flags & VISITORS != 0 {
            let vm = &self.now.vm;
            if let Some((troop, number, ..)) = vm.v09.visitor_placements.get(&entry.no) {
                who.extend(std::iter::repeat_n((-1, *troop), (*number).clamp(0, 200) as usize));
            } else if let Some((troop, _)) = vm.visitors.get(&entry.no).filter(|(troop, _)| *troop >= 0) {
                who.push((-1, *troop));
            }
        }
        who.into_iter().enumerate().map(|(n, (party, troop))| self.put(troop, party, entry, (at * 7 + n) as i64)).collect()
    }

    /// One agent of `troop` at an entry.
    fn put(&mut self, troop: i64, party: i64, entry: &Entry, n: i64) -> i64 {
        let vm = self.vm();
        let mut agent = vm.v09.next_spawn_agent_id;
        vm.v09.next_spawn_agent_id += 1;
        vm.agents.push(agent);
        let mut place = vm.v09.entry_positions.get(&entry.no).copied().unwrap_or(Pos { x_um: entry.no % 8 * 10_000_000, y_um: entry.no / 8 * 10_000_000, ..Pos::default() });
        place.x_um += n % 10 * 1_000_000;
        place.y_um += n / 10 * 1_000_000;
        vm.agent_positions.insert(agent, place);
        let team = match entry.flags >> 12 & 7 {
            0 => i64::from(entry.flags & ATTACKERS != 0),
            team => team - 1,
        };
        let state = vm.agent_state_mut(agent);
        state.troop = troop;
        state.party_id = party;
        state.entry_no = entry.no;
        state.team = team;
        state.defender = entry.flags & DEFENDERS != 0;
        state.alarmed = entry.ai & START_ALARMED != 0;
        state.group = entry.ai & 0xf;
        if troop == 0 {
            vm.v09.players.entry(0).or_default().agent_id = agent;
        }
        self.outfit(agent, Some(entry));
        agent = if self.now.vm.agents.contains(&agent) { agent } else { -1 };
        agent
    }

    /// Hit points and what somebody carries, of which an entry point may take or give some.
    fn outfit(&mut self, agent: i64, entry: Option<&Entry>) {
        let world = Rc::clone(&self.world);
        let mission = self.now.fight.as_ref().map_or(0, |fight| fight.mission as i64);
        let vm = self.vm();
        let troop_id = vm.agent_state(agent).troop;
        let troop = vm.troop_state(troop_id);
        let changed = entry.map(|entry| vm.mission_template_entry(mission, entry.no)).unwrap_or_default();
        let alter = entry.map_or(0, |entry| entry.alter) | changed.override_flags;
        let given: Vec<i64> = entry.map(|entry| entry.items.clone()).unwrap_or_default().into_iter().chain(changed.override_items).collect();
        let kind = |item: i64| vm.item_types.get(&item).copied().unwrap_or(0);
        let armour = |item: i64| vm.item_stats.get(&item).map_or(0, |stats| stats.head_armor + stats.body_armor + stats.leg_armor);
        // the player wears what is in the first ten places; the others put on what they have
        let own: Vec<i64> = troop.inventory.iter().filter(|(slot, held)| held.item >= 0 && (troop_id != 0 || **slot < uw_sim::TROOP_EQUIPMENT_SLOTS)).map(|(_, held)| held.item).collect();
        let mut slots = [-1_i64; uw_sim::AGENT_ITEM_SLOTS];
        // itp_type_*_armor and af_override_*
        for (slot, wanted, flag) in [(4, 12, 0x10), (5, 13, 0x20), (6, 14, 0x40), (7, 15, 0x80)] {
            let best = |from: &[i64]| from.iter().copied().filter(|item| kind(*item) == wanted).max_by_key(|item| armour(*item));
            slots[slot] = best(&given).or_else(|| best(&own).filter(|_| alter & flag == 0)).unwrap_or(-1);
        }
        let mut arms: Vec<i64> = given.iter().copied().filter(|item| melee(kind(*item)) || shoots(kind(*item)) || matches!(kind(*item), 5..=7 | 18)).collect();
        if alter & 0xf == 0 {
            for wanted in [&[2, 3, 4][..], &[SHIELD], &[8, 9, 10, 16, 17], &[5, 6, 18]] {
                let launcher = arms.iter().find_map(|item| ammo_of(kind(*item)));
                if arms.iter().any(|item| wanted.contains(&kind(*item))) {
                    continue;
                }
                arms.extend(own.iter().copied().find(|item| wanted.contains(&kind(*item)) && (!matches!(kind(*item), 5 | 6 | 18) || launcher == Some(kind(*item)))));
            }
        }
        for (slot, item) in slots.iter_mut().zip(arms.iter().take(4)) {
            *slot = *item;
        }
        let shot = arms.iter().copied().take(4).find(|item| shoots(kind(*item)));
        let first = shot.or_else(|| arms.iter().copied().find(|item| melee(kind(*item)))).unwrap_or(-1);
        let shield = arms.iter().copied().find(|item| kind(*item) == SHIELD).unwrap_or(-1);
        let ammo: Vec<(i64, i64)> = arms.iter().map(|item| (*item, vm.item_stats.get(item).map_or(0, |stats| stats.max_ammo))).filter(|(_, many)| *many > 0).collect();
        let horse = given.iter().copied().find(|item| kind(*item) == 1).or_else(|| own.iter().copied().find(|item| kind(*item) == 1).filter(|_| alter & 0x100 == 0));
        let skill = |name: &str| world.skills.iter().position(|skill| skill == name).and_then(|at| troop.skills.get(&(at as i64))).copied().unwrap_or(0);
        let most = 35 + troop.attributes.get(&0).copied().unwrap_or(0) + 2 * skill("ironflesh");
        // agents that a trigger brings in stay as it made them
        let whole = entry.is_some();
        let class = if horse.is_some() { 2 } else { i64::from(shot.is_some()) };
        let state = vm.agent_state_mut(agent);
        state.non_player = troop_id != 0;
        state.max_hp = most;
        state.hp = (most * troop.health.clamp(1, 100) / 100).max(1);
        state.item_slots = slots;
        state.wielded_items = [first, shield];
        state.ammo_by_item.extend(ammo);
        state.class = class;
        state.division = class;
        if let (Some(item), true) = (horse, whole) {
            let place = vm.agent_positions.get(&agent).copied().unwrap_or_default();
            let mount = vm.v09.next_spawn_agent_id;
            vm.v09.next_spawn_agent_id += 1;
            vm.agents.push(mount);
            vm.agent_positions.insert(mount, place);
            let hp = vm.item_stats.get(&item).map_or(100, |stats| stats.hit_points.max(1));
            *vm.agent_state_mut(mount) = AgentState { is_horse: true, human: false, horse_item: item, rider: agent, hp, max_hp: hp, ..AgentState::default() };
            vm.agent_state_mut(agent).horse = mount;
        }
    }

    /// Somebody has come: ti_on_agent_spawn.
    fn met(&mut self, agent: i64) {
        self.fight_mut().up.insert(agent);
        self.event(-25.0, &[agent]);
        let horse = self.now.vm.agent_states.get(&agent).map_or(-1, |state| state.horse);
        if horse >= 0 && self.fight_mut().up.insert(horse) {
            self.event(-25.0, &[horse]);
        }
    }

    /// Teams fight each other unless the mission says otherwise.
    fn sides(&mut self) {
        let vm = self.vm();
        let teams: BTreeSet<i64> = vm.agent_states.values().filter(|state| !state.is_horse).map(|state| state.team).collect();
        for a in &teams {
            for b in teams.iter().filter(|b| *b != a) {
                vm.v09.team_relations.entry((*a, *b)).or_insert(-1);
            }
        }
        let player = vm.v09.players.get(&0).map_or(-1, |player| player.agent_id);
        let team = vm.agent_states.get(&player).map_or(0, |state| state.team);
        let changed: Vec<(i64, bool)> = vm.agent_states.iter().map(|(id, state)| (*id, state.ally, state.team == team || vm.v09.team_relations.get(&(state.team, team)).is_some_and(|value| *value >= 0))).filter(|(_, was, is)| was != is).map(|(id, _, is)| (id, is)).collect();
        for (id, ally) in changed {
            vm.agent_state_mut(id).ally = ally;
        }
    }

    /// Runs the mission's triggers that wait for `check`; what they answered, or -1.
    fn event(&mut self, check: f64, params: &[i64]) -> i64 {
        let Some(fight) = &self.now.fight else { return -1 };
        let (world, mission, now) = (Rc::clone(&self.world), fight.mission, fight.ms as f64 / 1000.0);
        self.vm().trigger_result = -1;
        for (at, trigger) in world.missions[mission].triggers.iter().enumerate().filter(|(_, trigger)| trigger.check == check) {
            if self.now.fight.as_ref().is_none_or(|fight| fight.clocks[at].next > now) {
                continue;
            }
            self.vm().trigger_params = params.to_vec();
            if !self.run(&trigger.name, &trigger.condition) {
                continue;
            }
            let again = if trigger.rearm >= ONCE { f64::INFINITY } else { now + trigger.rearm };
            self.fight_mut().clocks[at].next = again;
            if trigger.delay > 0.0 {
                self.fight_mut().clocks[at].due = Some(now + trigger.delay);
            } else {
                self.does(&trigger.name, &trigger.consequence);
            }
        }
        self.now.vm.trigger_result
    }

    /// The triggers that look every few seconds, and the delayed ones.
    fn timed(&mut self) {
        let fight = self.now.fight.as_ref().expect("a fight is on");
        let (world, mission, now) = (Rc::clone(&self.world), fight.mission, fight.ms as f64 / 1000.0);
        for (at, trigger) in world.missions[mission].triggers.iter().enumerate() {
            let clock = self.fight_mut().clocks[at].clone();
            if let Some(due) = clock.due {
                if due <= now {
                    self.fight_mut().clocks[at].due = None;
                    self.does(&trigger.name, &trigger.consequence);
                }
                continue;
            }
            if trigger.check < 0.0 || clock.next > now {
                continue;
            }
            self.fight_mut().clocks[at].next = if trigger.check > 0.0 { clock.next + trigger.check } else { now };
            if self.run(&trigger.name, &trigger.condition) {
                if trigger.rearm > 0.0 {
                    self.fight_mut().clocks[at].next = if trigger.rearm >= ONCE { f64::INFINITY } else { now + trigger.delay + trigger.rearm };
                }
                if trigger.delay > 0.0 {
                    self.fight_mut().clocks[at].due = Some(now + trigger.delay);
                } else {
                    self.does(&trigger.name, &trigger.consequence);
                }
            }
        }
    }

    /// Who came or fell since the last look, by whatever means.
    fn notice(&mut self) {
        let mut by: BTreeMap<i64, i64> = BTreeMap::new();
        for (dealer, victim) in std::mem::take(&mut self.vm().v09.blows) {
            by.insert(victim, dealer);
        }
        let new: Vec<i64> = self.now.vm.agents.iter().copied().filter(|id| !self.now.fight.as_ref().is_some_and(|fight| fight.up.contains(id))).collect();
        for agent in new {
            let state = self.now.vm.agent_state(agent);
            if !state.alive || !state.active {
                continue;
            }
            if !state.is_horse && state.item_slots.iter().all(|item| *item < 0) {
                self.outfit(agent, None);
            }
            self.met(agent);
        }
        let up: Vec<i64> = self.fight_mut().up.iter().copied().collect();
        for agent in up {
            let there = self.now.vm.agents.contains(&agent);
            if there && self.now.vm.agent_states.get(&agent).is_some_and(|state| state.alive) {
                continue;
            }
            self.fight_mut().up.remove(&agent);
            if there {
                self.down(agent, by.get(&agent).copied().unwrap_or(-1), true);
            }
        }
    }

    /// Somebody fell: ti_on_agent_killed_or_wounded, or ti_on_agent_knocked_down.
    fn down(&mut self, victim: i64, killer: i64, blunt: bool) {
        self.fight_mut().up.remove(&victim);
        let vm = self.vm();
        let state = vm.agent_state(victim);
        let wounded = !state.is_horse && (blunt || vm.hero_troops.contains(&state.troop) || state.troop == 0);
        let fallen = vm.agent_state_mut(victim);
        (fallen.hp, fallen.alive, fallen.wounded) = (0, false, wounded);
        let player = vm.v09.players.get(&0).map_or(-1, |player| player.agent_id);
        if killer >= 0 && killer != victim && !state.is_horse {
            let by = vm.agent_state_mut(killer);
            if wounded { by.wounded_count += 1 } else { by.kill_count += 1 }
        }
        if victim == player {
            vm.v09.main_hero_fallen_flag = true;
        }
        if state.horse >= 0 {
            vm.agent_state_mut(state.horse).rider = -1;
        }
        if state.is_horse && state.rider >= 0 {
            vm.agent_state_mut(state.rider).horse = -1;
        }
        if victim == player || killer == player {
            let line = format!("  {} is down{}.", self.agent_name(victim), if killer >= 0 { format!(", by {}", self.agent_name(killer)) } else { String::new() });
            self.say(line);
        }
        let which = if state.no_death_knock_down_only { -27.0 } else { -26.0 };
        self.event(which, &[victim, killer, i64::from(wounded)]);
    }

    fn agent_name(&self, agent: i64) -> String {
        let vm = &self.now.vm;
        let Some(state) = vm.agent_states.get(&agent) else { return "nobody".to_owned() };
        let names = if state.is_horse { vm.item_names.get(&state.horse_item) } else { vm.troop_names.get(&state.troop) };
        self.shown(names.map_or("somebody", String::as_str))
    }

    /// A blow lands: ti_on_agent_hit may change what it does.
    fn blow(&mut self, dealer: i64, victim: i64, damage: i64, blunt: bool) {
        let vm = self.vm();
        vm.regs[0] = vm.agent_states.get(&dealer).map_or(-1, |state| state.wielded_items[0]);
        vm.positions[0] = vm.agent_positions.get(&victim).copied().unwrap_or_default();
        let answer = self.event(-28.0, &[victim, dealer, damage]);
        let damage = if answer >= 0 { answer } else { damage };
        let vm = self.vm();
        let state = vm.agent_state_mut(victim);
        if !state.alive || damage <= 0 {
            return;
        }
        state.alarmed = true;
        state.hp = (state.hp - damage).max(0);
        if state.hp == 0 {
            self.down(victim, dealer, blunt);
        }
    }

    /// Everybody who is on their feet walks, strikes or runs.
    fn act_all(&mut self) {
        let fight = self.now.fight.as_ref().expect("a fight is on");
        let (mission, now, fights) = (fight.mission, fight.ms, fight.fights);
        let battle = self.world.missions[mission].flags & BATTLE_MODE != 0;
        let vm = &self.now.vm;
        let player = vm.v09.players.get(&0).map_or(-1, |player| player.agent_id);
        let people: Vec<(i64, i64, Pos)> = vm.agents.iter().filter_map(|id| vm.agent_states.get(id).filter(|state| state.alive && state.active && !state.is_horse).map(|state| (*id, state.team, vm.agent_positions.get(id).copied().unwrap_or_default()))).collect();
        let far = |a: &Pos, b: &Pos| ((a.x_um - b.x_um) as f64 / 1e6).hypot((a.y_um - b.y_um) as f64 / 1e6);
        for (agent, team, at) in &people {
            let vm = &self.now.vm;
            let Some(state) = vm.agent_states.get(agent).filter(|state| state.alive) else { continue };
            let enemy = |other: i64| other != *team && vm.v09.team_relations.get(&(*team, other)).is_none_or(|value| *value < 0);
            let forward = *agent == player && self.now.fight.as_ref().is_some_and(|fight| fight.held.contains(&(true, 0)));
            let foe = people.iter().filter(|(other, other_team, _)| enemy(*other_team) && vm.agent_states.get(other).is_some_and(|state| state.alive)).map(|(other, _, place)| (*other, *place, far(at, place))).min_by(|a, b| a.2.total_cmp(&b.2));
            let willing = if *agent == player { fights } else { battle || state.alarmed };
            let weapon = state.wielded_items[0];
            let stats = vm.item_stats.get(&weapon).copied().unwrap_or_default();
            let kind = vm.item_types.get(&weapon).copied().unwrap_or(0);
            let ranged = shoots(kind);
            let reach = if ranged { 40.0 } else { 1.0 + stats.weapon_length as f64 / 100.0 };
            let speed = if state.horse >= 0 { 10.0 } else { 5.0 } * state.speed_modifier as f64 / 100.0;
            let step = speed * FRAME as f64 / 1000.0;
            let mut goal = None;
            if forward {
                goal = Some((Pos { y_um: at.y_um + 1_000_000_000, ..*at }, 0.0));
            } else if state.routed {
                goal = state.run_away_destination.map(|to| (to, 0.0)).or_else(|| foe.map(|(_, place, _)| (Pos { x_um: 2 * at.x_um - place.x_um, y_um: 2 * at.y_um - place.y_um, ..*at }, 0.0)));
            } else if state.scripted_mode {
                goal = Some((state.scripted_destination, 0.0));
            }
            let strikes = willing && !state.routed && !state.scripted_no_attack && !forward;
            let near = foe.filter(|(_, _, away)| strikes && *away <= reach);
            if goal.is_none() && strikes && near.is_none() {
                goal = foe.map(|(_, place, _)| (place, reach * 0.8));
            }
            if let (Some((to, stop)), false) = (goal, state.no_dynamics) {
                let away = far(at, &to);
                let part = (step.min(away - stop) / away.max(0.001)).max(0.0);
                let next = Pos { x_um: at.x_um + ((to.x_um - at.x_um) as f64 * part) as i64, y_um: at.y_um + ((to.y_um - at.y_um) as f64 * part) as i64, ..*at };
                let horse = state.horse;
                let vm = self.vm();
                vm.agent_positions.insert(*agent, next);
                if horse >= 0 {
                    vm.agent_positions.insert(horse, next);
                }
            }
            if let Some((victim, ..)) = near {
                self.strike(*agent, victim, stats, kind, now);
            }
        }
    }

    fn strike(&mut self, dealer: i64, victim: i64, stats: uw_sim::ItemStats, kind: i64, now: i64) {
        let ready = *self.fight_mut().ready.entry(dealer).or_insert(now + 400);
        if ready > now {
            return;
        }
        let ranged = shoots(kind);
        let rating = if stats.speed_rating > 0 { stats.speed_rating } else { 100 };
        let state = self.now.vm.agent_state(dealer);
        let pace = if ranged { state.reload_speed_modifier } else { state.use_speed_modifier }.max(10);
        self.fight_mut().ready.insert(dealer, now + if ranged { 3_000 } else { 1_400 } * 10_000 / (rating * pace));
        if ranged {
            // the last shot is followed by the sword
            let vm = self.vm();
            let ammo = state.item_slots[..4].iter().copied().find(|item| match ammo_of(kind) {
                Some(needed) => vm.item_types.get(item) == Some(&needed),
                None => *item == state.wielded_items[0],
            });
            let left = ammo.and_then(|item| state.ammo_by_item.get(&item)).copied().unwrap_or(0);
            if left <= 0 {
                let sword = state.item_slots[..4].iter().copied().find(|item| vm.item_types.get(item).is_some_and(|kind| melee(*kind)));
                vm.agent_state_mut(dealer).wielded_items[0] = sword.unwrap_or(-1);
                return;
            }
            if let Some(item) = ammo {
                vm.agent_state_mut(dealer).ammo_by_item.insert(item, left - 1);
            }
        }
        let luck = (self.vm().next_rand_u64() >> 20) as i64 % 100;
        let force = 60 + (self.vm().next_rand_u64() >> 20) as i64 % 41;
        let shield = self.now.vm.agent_state(victim).wielded_items[1] >= 0;
        if luck < if ranged { 60 } else if shield { 50 } else { 25 } {
            return;
        }
        let vm = &self.now.vm;
        let (raw, how) = if stats.swing_damage >= stats.thrust_damage { (stats.swing_damage, stats.swing_damage_type) } else { (stats.thrust_damage, stats.thrust_damage_type) };
        // bare hands
        let (raw, how) = if raw == 0 { (5, 2) } else { (raw, how) };
        let troop = vm.troop_state(state.troop);
        let strength = troop.attributes.get(&0).copied().unwrap_or(0) / 5;
        let power = self.world.skills.iter().position(|skill| skill == "power_strike").and_then(|at| troop.skills.get(&(at as i64))).copied().unwrap_or(0);
        let armour: i64 = vm.agent_state(victim).item_slots[4..].iter().filter_map(|item| vm.item_stats.get(item)).map(|stats| stats.body_armor + stats.head_armor / 2 + stats.leg_armor / 2).sum();
        let armour = if how == 0 { armour * 2 } else { armour };
        let changed = if ranged { state.ranged_damage_modifier } else { state.damage_modifier };
        let damage = (raw + strength) * force / 100 * (100 + if ranged { 0 } else { 8 * power }) / (100 + armour) * changed / 100;
        self.blow(dealer, victim, damage.max(1), how == 2);
    }

    /// Lets `seconds` pass. `false` when the scene ended before.
    fn pass(&mut self, ms: i64) -> bool {
        let until = self.now.fight.as_ref().map_or(0, |fight| fight.ms + ms);
        while let Some(fight) = self.now.fight.as_mut() {
            if self.stopped.is_some() {
                return false;
            }
            if fight.ms >= until {
                return true;
            }
            fight.ms += FRAME;
            let (held, clicked) = (fight.held.clone(), std::mem::take(&mut fight.clicked));
            let of = |keys: &BTreeSet<Key>, game: bool| keys.iter().filter(|key| key.0 == game).map(|key| key.1).collect::<BTreeSet<i64>>();
            let down: BTreeSet<Key> = held.union(&clicked).copied().collect();
            let vm = self.vm();
            vm.advance_mission_ms(FRAME);
            (vm.v09.keys_down, vm.v09.game_keys_down) = (of(&down, false), of(&down, true));
            (vm.v09.keys_clicked, vm.v09.game_keys_clicked) = (of(&clicked, false), of(&clicked, true));
            self.timed();
            self.notice();
            self.act_all();
            self.notice();
            let world = Rc::clone(&self.world);
            for (at, more) in std::mem::take(&mut self.vm().v09.reinforcements) {
                if let Some((at, entry)) = usize::try_from(at).ok().and_then(|at| Some((at, world.missions[self.fight_mut().mission].entries.get(at)?))) {
                    for agent in self.arrive(at, entry, more) {
                        self.met(agent);
                    }
                }
            }
            self.sides();
            self.over_the_scene();
            let there = self.now.vm.agents.len() as u64;
            self.toil(500 + there * there / 4);
            let now = self.fight_mut().ms;
            if self.now.vm.v09.mission_finished && self.fight_mut().ends.is_none() {
                self.fight_mut().ends = Some(now + self.now.vm.v09.finish_mission_delay.unwrap_or(0).max(0) * 1000);
            }
            if self.fight_mut().ends.is_some_and(|ends| ends <= now) {
                self.over_fight();
                return false;
            }
        }
        false
    }

    /// A `hud` or another screen of the mod that a mission opened lives as long as the scene does.
    fn over_the_scene(&mut self) {
        let Some(id) = self.now.vm.current_presentation.filter(|id| self.now.vm.presentations.contains_key(id)) else { return };
        let name = self.drawn_name(id);
        self.did(&name);
        self.run_with(&name, |vm| vm.presentation_frame(FRAME).map(|()| true));
    }

    /// The mission ended by itself.
    fn over_fight(&mut self) {
        let Screen::Scene { menu, .. } = self.now.screen.clone() else { return };
        self.vm().close_presentation();
        let line = self.standing();
        self.say(line);
        self.clear_fight();
        self.scene_ends("by its own triggers", menu);
    }

    /// Takes the agents away; what a battle did to the parties stays.
    pub(super) fn clear_fight(&mut self) {
        let Some(fight) = self.now.fight.take() else { return };
        let commits = self.world.missions[fight.mission].flags & COMMIT_CASUALTIES != 0;
        let vm = self.vm();
        if commits {
            let fallen: Vec<(i64, i64, bool)> = vm.agent_states.values().filter(|state| !state.alive && !state.is_horse && state.party_id >= 0).map(|state| (state.party_id, state.troop, state.wounded)).collect();
            for (party, troop, wounded) in fallen {
                let Some(stacks) = vm.party_member_stacks.get_mut(&party) else { continue };
                if let Some(stack) = stacks.iter_mut().find(|stack| stack.troop == troop) {
                    if wounded { stack.wounded = (stack.wounded + 1).min(stack.count) } else { stack.count -= 1 }
                }
                stacks.retain(|stack| stack.count > 0);
            }
            let player = vm.v09.players.get(&0).map_or(-1, |player| player.agent_id);
            if let Some((hp, most)) = vm.agent_states.get(&player).map(|state| (state.hp, state.max_hp.max(1))) {
                vm.troop_state_mut(0).health = hp * 100 / most;
            }
        }
        vm.agents.clear();
        vm.agent_states.clear();
        vm.agent_positions.clear();
        vm.v09.keys_down.clear();
        vm.v09.keys_clicked.clear();
        vm.v09.game_keys_down.clear();
        vm.v09.game_keys_clicked.clear();
        vm.v09.mission_finished = false;
        vm.v09.finish_mission_delay = None;
        vm.v09.main_hero_fallen_flag = false;
    }

    /// `win` and `lose` in a scene that is played: the losers fall where they stand.
    pub(super) fn cut_short(&mut self, outcome: &str) {
        if self.now.fight.is_none() {
            return;
        }
        self.vm().close_presentation();
        self.sides();
        let vm = self.vm();
        let player = vm.v09.players.get(&0).map_or(-1, |player| player.agent_id);
        for (id, state) in vm.agent_states.iter_mut() {
            if (outcome == "win" && !state.ally && !state.is_horse) || (outcome == "lose" && state.ally && !state.is_horse) || (outcome == "lose" && *id == player) {
                (state.hp, state.alive, state.wounded) = (0, false, true);
            }
        }
    }

    pub(super) fn standing(&self) -> String {
        let vm = &self.now.vm;
        let count = |ally: bool| vm.agent_states.values().filter(|state| state.alive && state.active && !state.is_horse && state.non_player && state.ally == ally).count();
        let player = vm.v09.players.get(&0).and_then(|player| vm.agent_states.get(&player.agent_id));
        let you = player.map_or("you are not here".to_owned(), |state| if state.alive { format!("you have {} of {} hit points", state.hp, state.max_hp) } else { "you are down".to_owned() });
        let ms = self.now.fight.as_ref().map_or(0, |fight| fight.ms);
        format!("({}.{} seconds in: {you}; {} with you, {} against you)", ms / 1000, ms % 1000 / 100, count(true), count(false))
    }

    /// What a typed key is: `f`, `left shift`, `keyF`, or an action of the game: `gk_jump`, `jump`.
    fn key(&self, typed: &str) -> Result<Key, String> {
        let word = uw_core::pascal::snake(&typed.trim().replace([' ', '-'], "_"));
        let word = word.trim_start_matches("key_");
        let of = |name: String| self.world.atlas.constant(&name).and_then(|constant| constant.value.as_i64());
        if let Some(code) = of(format!("key_{word}")) {
            return Ok((false, code));
        }
        let action = word.trim_start_matches("gk_").trim_start_matches("game_");
        of(format!("gk_{action}")).map(|code| (true, code)).ok_or_else(|| format!("no key called '{}'; write it as the game's constants do: press f, press left shift, press space, press jump", typed.trim()))
    }

    /// The agent a typed word means.
    fn agent(&self, word: &str) -> Result<i64, String> {
        let vm = &self.now.vm;
        let word = word.trim();
        let player = vm.v09.players.get(&0).map_or(-1, |player| player.agent_id);
        if ["", "me", "player"].contains(&word.to_lowercase().as_str()) {
            return Ok(player);
        }
        if let Some(id) = number(word).or_else(|| self.var(word)).or_else(|| word.starts_with('$').then(|| self.now.vm.global(word))) {
            return vm.agents.contains(&id).then_some(id).ok_or_else(|| format!("nobody here has the number {id}"));
        }
        // the nearest one on their feet, else the first who fell
        let at = vm.agent_positions.get(&player).copied().unwrap_or_default();
        let away = |id: &i64| vm.agent_positions.get(id).map_or(0.0, |place| ((place.x_um - at.x_um) as f64).hypot((place.y_um - at.y_um) as f64));
        let wanted = |state: &AgentState| match word {
            "enemy" => Ok(!state.ally),
            "ally" | "friend" => Ok(state.ally),
            _ => self.world.find(word, &["troops"]).map(|(_, id)| state.troop == id),
        };
        let mut found = Vec::new();
        for id in &vm.agents {
            if let Some(state) = vm.agent_states.get(id).filter(|state| !state.is_horse && *id != player)
                && wanted(state)?
            {
                found.push((!state.alive, away(id), *id));
            }
        }
        found.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        found.first().map(|one| one.2).ok_or_else(|| format!("there is no {word} here"))
    }

    /// What `expect` can ask of a scene that is played.
    pub(super) fn of_fight(&self, word: &str, rest: &str) -> Option<Result<i64, String>> {
        let fight = self.now.fight.as_ref()?;
        let vm = &self.now.vm;
        let up = |ally: bool| vm.agent_states.values().filter(|state| state.alive && state.active && !state.is_horse && state.non_player && state.ally == ally).count() as i64;
        let player = vm.v09.players.get(&0).map_or(-1, |player| player.agent_id);
        let one = |read: fn(&AgentState) -> i64| Some(self.agent(rest).map(|id| vm.agent_states.get(&id).map_or(0, read)));
        match word {
            "enemies" if rest.is_empty() => Some(Ok(up(false))),
            "allies" if rest.is_empty() => Some(Ok(up(true))),
            "seconds" if rest.is_empty() => Some(Ok(fight.ms / 1000)),
            "kills" if rest.is_empty() => Some(Ok(vm.agent_states.get(&player).map_or(0, |state| state.kill_count + state.wounded_count))),
            "agents" if rest.is_empty() => Some(Ok(vm.agents.len() as i64)),
            "agents" => Some(self.world.find(rest, &["troops"]).map(|(_, id)| vm.agent_states.values().filter(|state| state.alive && state.active && !state.is_horse && state.troop == id).count() as i64)),
            "health" => one(|state| state.hp * 100 / state.max_hp.max(1)),
            "hitpoints" => one(|state| state.hp),
            "speed" => one(|state| state.speed_modifier),
            "team" => one(|state| state.team),
            _ => None,
        }
    }

    /// Whether an `expect` asks for something only a played scene has.
    pub(super) fn asks_fight(word: &str) -> bool {
        ["enemies", "allies", "seconds", "kills", "agents", "health", "hitpoints", "speed", "team"].contains(&word)
    }

    /// `press`, `hold`, `release`, `fight`, `hit`, `answer` and `wait 5 seconds` in a scene.
    pub(super) fn in_scene(&mut self, word: &str, rest: &str) -> Result<(), String> {
        self.enter()?;
        // `f 3 seconds`, `for 3 seconds`
        let time = |text: &str| -> (String, Option<i64>) {
            let mut words: Vec<&str> = text.split_whitespace().collect();
            let timed = words.len() >= 2 && words[words.len() - 1].starts_with("sec");
            let ms = if timed { words[words.len() - 2].parse::<f64>().ok().filter(|n| *n > 0.0 && *n <= 3600.0).map(|n| (n * 1000.0) as i64) } else { None };
            if ms.is_some() {
                words.truncate(words.len() - 2);
                if words.last() == Some(&"for") {
                    words.pop();
                }
            }
            (words.join(" "), ms)
        };
        let (what, ms) = time(rest);
        match word {
            "press" => {
                let key = self.key(&what)?;
                self.fight_mut().clicked.insert(key);
                // ti_tab_pressed, ti_inventory_key_pressed, ti_escape_pressed
                let named = |name: &str| self.key(name).ok() == Some(key);
                let event = if named("tab") { -21.0 } else if named("inventory_window") { -22.0 } else if named("escape") { -23.0 } else { 0.0 };
                // Native's towns answer 1 to be left at once
                if event != 0.0 && self.event(event, &[]) == 1 && event == -21.0 {
                    self.over_fight();
                    return Ok(());
                }
                if !self.pass(ms.unwrap_or(2 * FRAME)) {
                    return Ok(());
                }
            }
            "hold" => {
                let key = self.key(&what)?;
                let fight = self.fight_mut();
                fight.held.insert(key);
                fight.clicked.insert(key);
                if !self.pass(ms.unwrap_or(FRAME)) {
                    return Ok(());
                }
                if ms.is_some() {
                    self.fight_mut().held.remove(&key);
                }
            }
            "release" => {
                let key = self.key(&what)?;
                self.fight_mut().held.remove(&key);
                self.pass(FRAME);
            }
            "answer" => {
                // the first answer of a question box is 0
                let answer = match what.to_ascii_lowercase().as_str() {
                    "yes" => 0,
                    "no" => 1,
                    _ => return Err("say `answer yes` or `answer no`".to_owned()),
                };
                self.event(-8.0, &[answer]);
                self.pass(FRAME);
            }
            "hit" => {
                let (who, damage) = what.rsplit_once(' ').and_then(|(who, last)| Some((who, number(last)?))).unwrap_or((what.as_str(), 20));
                let victim = self.agent(who)?;
                let player = self.agent("player")?;
                let dealer = if victim == player { self.agent("enemy").unwrap_or(-1) } else { player };
                self.blow(dealer, victim, damage, true);
                self.pass(FRAME);
            }
            "wait" => {
                self.pass(ms.ok_or("say: wait 5 seconds")?);
            }
            _ => {
                self.fight_mut().fights = true;
                let on = match ms {
                    Some(ms) => self.pass(ms),
                    None => {
                        let mut on = true;
                        let mut quiet = 0;
                        while on && quiet < 15 && self.fight_mut().ms < LONGEST {
                            on = self.pass(1000);
                            let over = self.now.vm.v09.main_hero_fallen_flag || !self.now.vm.agent_states.values().any(|state| state.alive && !state.ally && !state.is_horse);
                            quiet = if over { quiet + 1 } else { 0 };
                        }
                        on
                    }
                };
                if !on {
                    return Ok(());
                }
                self.fight_mut().fights = false;
            }
        }
        if self.now.fight.is_some() {
            let line = self.standing();
            self.say(line);
        }
        Ok(())
    }
}
