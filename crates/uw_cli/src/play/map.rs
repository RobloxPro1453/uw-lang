//! The hours on the map: parties ride where their orders send them, chase whom they can beat, run from whom they
//! cannot, and fight. What happens then (the menu of an encounter, what a battle costs) is the module's own scripts.
//!
//! What follows the kit: the behaviours and party flags (header_parties.py), that `ti_on_party_encounter` and
//! `game_event_party_encounter` come with a meeting, and `game_event_simulate_battle` each hour of a battle, until it
//! answers 1, and `game_event_battle_end` after it (module_scripts.py).
//!
//! What is only a rough model, for the kit does not say how the game does it:
//! - everybody rides as the crow flies, 6 map units an hour less one for each 50 heads and one for
//!   each 10 of goods it carries, and never less than 3;
//! - a party sees 8 units far. It chases an enemy when its own strength (each head counts ten and its level), times its
//!   courage over 8, is greater, and its aggressiveness is not 0; it runs when it is weaker than half of that;
//! - the player is left alone beside a town, a castle or a village. Out on the road (after `ride`, or `go` to a party
//!   that moves) they can be caught, and whoever caught them lets six hours pass before the next try.

use super::*;
use std::collections::HashMap;

/// `pf_is_static`, `pf_dont_attack_civilians` and `pf_civilian` (header_parties.py).
const STATIC: i64 = 0x400;
const SPARES_CIVILIANS: i64 = 0x200_0000;
const CIVILIAN: i64 = 0x400_0000;
/// Map units.
const SIGHT: f64 = 8.0;
/// Hours between two tries of one party to catch the player.
const CALM: i64 = 6;

/// Two parties in a battle, the one that was caught first.
type Battle = (i64, i64);

#[derive(Clone, Default)]
pub(super) struct Road {
    /// The player is out where others can catch them.
    open: bool,
    /// Nobody hunts anybody: for a test of something else than the dangers of the road.
    pub(super) peace: bool,
    /// Party -> the hour from which it may go for the player again.
    calm: BTreeMap<i64, i64>,
    battles: Vec<Battle>,
}

fn away(a: &Pos, b: &Pos) -> f64 {
    ((a.x_um - b.x_um) as f64 / 1e6).hypot((a.y_um - b.y_um) as f64 / 1e6)
}

/// `from`, moved up to `far` units toward `to`.
fn toward(from: Pos, to: &Pos, far: f64) -> Pos {
    let left = away(&from, to);
    if left <= far {
        return Pos { x_um: to.x_um, y_um: to.y_um, ..from };
    }
    let part = far / left;
    Pos { x_um: from.x_um + ((to.x_um - from.x_um) as f64 * part) as i64, y_um: from.y_um + ((to.y_um - from.y_um) as f64 * part) as i64, ..from }
}

fn heads(vm: &Vm, party: i64) -> i64 {
    vm.party_member_stacks.get(&party).into_iter().flatten().map(|stack| stack.count).sum()
}

/// What a party and those with it are worth in a fight.
fn strength(vm: &Vm, party: i64) -> i64 {
    let with = vm.party_attachments.get(&party).map(Vec::as_slice).unwrap_or_default();
    let fit = |party: &i64| vm.party_member_stacks.get(party).into_iter().flatten().map(|stack| (stack.count - stack.wounded).max(0) * (10 + vm.troop_levels.get(&stack.troop).copied().unwrap_or(1))).sum::<i64>();
    std::iter::once(&party).chain(with).map(fit).sum()
}

fn speed(vm: &Vm, party: i64) -> f64 {
    // `pf_carry_goods` (header_parties.py)
    let goods = vm.party_states.get(&party).map_or(0, |state| state.flags >> 48 & 0xff);
    (6.0 - heads(vm, party) as f64 / 50.0 - goods as f64 / 10.0).max(3.0)
}

impl Play {
    fn is_static(&self, party: i64) -> bool {
        self.now.vm.party_states.get(&party).is_some_and(|state| state.flags & STATIC != 0)
    }

    fn put_party(&mut self, party: i64, at: Pos, town: i64) {
        let vm = self.vm();
        vm.set_party_position(party, at);
        vm.party_state_mut(party).cur_town = town;
        for with in vm.party_attachments.get(&party).cloned().unwrap_or_default() {
            vm.set_party_position(with, at);
        }
    }

    /// An hour of riding; who caught the player, if anybody did.
    pub(super) fn ride(&mut self) -> Option<i64> {
        // looking who is near whom
        self.toil(100_000);
        let vm = &self.now.vm;
        let hours = vm.current_hours;
        let free = |party: &i64| !vm.party_attached_to.get(party).is_some_and(|to| *to >= 0) && !vm.v09.party_disabled.contains(party) && !self.is_static(*party);
        let fighting: BTreeSet<i64> = self.now.road.battles.iter().flat_map(|(a, b)| [*a, *b]).collect();
        let movers: Vec<(i64, Pos)> = vm.parties.iter().copied().filter(|party| *party != 0 && !fighting.contains(party) && free(party) && heads(vm, *party) > 0).map(|party| (party, vm.party_position(party))).collect();

        // who is near whom: the map in squares as wide as anybody sees
        let square = |at: &Pos| ((at.x_um as f64 / 1e6 / SIGHT).floor() as i64, (at.y_um as f64 / 1e6 / SIGHT).floor() as i64);
        let mut squares: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (at, (_, place)) in movers.iter().enumerate() {
            squares.entry(square(place)).or_default().push(at);
        }
        let me = vm.party_position(0);
        let faction = |party: i64| vm.party_states.get(&party).map_or(0, |state| state.faction);
        let mut worth: HashMap<i64, i64> = HashMap::new();
        let mut worth = |party: i64| *worth.entry(party).or_insert_with(|| strength(vm, party));

        let mut moves: Vec<(i64, Pos, i64)> = Vec::new();
        // these ride last, after whom they hunt: who aims at where the prey was an hour ago never gets it
        let mut hunts: Vec<(i64, i64, f64)> = Vec::new();
        for (party, at) in &movers {
            let state = vm.party_states.get(party);
            let (flags, aggressive, courage) = state.map_or((0, 0, 8), |state| (state.flags, state.aggressiveness, state.courage));
            let (x, y) = square(at);
            let mut near: Vec<(f64, i64, Pos)> = Vec::new();
            for (dx, dy) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy))) {
                for other in squares.get(&(x + dx, y + dy)).into_iter().flatten() {
                    let (other, place) = &movers[*other];
                    if other != party && away(at, place) <= SIGHT && vm.relation(faction(*party), faction(*other)) < 0 {
                        near.push((away(at, place), *other, *place));
                    }
                }
            }
            let ignores = state.is_some_and(|state| state.ignore_player_until_hours > hours) || self.now.road.calm.get(party).is_some_and(|until| *until > hours);
            let ordered = vm.party_ai.get(party).is_some_and(|ai| ai.behavior == 4 && ai.object == 0);
            if self.now.road.open && !ignores && away(at, &me) <= SIGHT && (ordered || vm.relation(faction(*party), faction(0)) < 0) {
                near.push((away(at, &me), 0, me));
            }
            if self.now.road.peace {
                near.clear();
            }
            near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));

            let mut order = None;
            for (_, other, place) in &near {
                let (mine, theirs) = (worth(*party) * courage.max(1) / 8, worth(*other));
                let spared = flags & SPARES_CIVILIANS != 0 && vm.party_states.get(other).is_some_and(|state| state.flags & CIVILIAN != 0);
                if theirs > 2 * mine {
                    // straight away from them
                    order = Some((Pos { x_um: 2 * at.x_um - place.x_um + 1, y_um: 2 * at.y_um - place.y_um, ..*at }, None, true));
                    break;
                }
                if aggressive > 0 && mine > theirs && !spared && order.is_none() {
                    order = Some((*place, Some(*other), false));
                }
            }
            let far = speed(vm, *party);
            if let Some((_, Some(prey), _)) = order {
                hunts.push((*party, prey, far));
                continue;
            }
            if let Some((goal, _, runs)) = order {
                let next = if runs { let left = away(at, &goal).max(0.001); toward(*at, &Pos { x_um: at.x_um + ((goal.x_um - at.x_um) as f64 / left * far) as i64, y_um: at.y_um + ((goal.y_um - at.y_um) as f64 / left * far) as i64, ..*at }, far) } else { toward(*at, &goal, far) };
                moves.push((*party, next, -1));
                continue;
            }
            let Some(ai) = vm.party_ai.get(party) else { continue };
            let there = vm.parties.contains(&ai.object) && !vm.v09.party_disabled.contains(&ai.object);
            // `ai_bhvr_*` (header_parties.py)
            let (goal, town) = match ai.behavior {
                1 | 10 | 11 if there => (vm.party_position(ai.object), self.is_static(ai.object).then_some(ai.object)),
                4 if there => {
                    if !self.is_static(ai.object) && (ai.object != 0 || self.now.road.open && !ignores) {
                        hunts.push((*party, ai.object, far));
                        continue;
                    }
                    (vm.party_position(ai.object), self.is_static(ai.object).then_some(ai.object))
                }
                5 if there => {
                    let from = vm.party_position(ai.object);
                    if away(at, &from) > 2.0 * SIGHT {
                        continue;
                    }
                    (Pos { x_um: 2 * at.x_um - from.x_um + 1, y_um: 2 * at.y_um - from.y_um, ..*at }, None)
                }
                2 | 3 => {
                    // round and round, a sixth of the circle at a time
                    let angle = ((party * 7 + hours / 4) % 6) as f64 * std::f64::consts::FRAC_PI_3;
                    let round = ai.patrol_radius_km.clamp(0, 100) as f64 * 1e6;
                    let middle = if ai.behavior == 3 && there { vm.party_position(ai.object) } else { ai.target_position };
                    (Pos { x_um: middle.x_um + (angle.cos() * round) as i64, y_um: middle.y_um + (angle.sin() * round) as i64, ..middle }, None)
                }
                6 | 9 => (ai.target_position, None),
                _ => continue,
            };
            let next = toward(*at, &goal, far);
            let town = if away(&next, &goal) < 0.001 { town.unwrap_or(-1) } else { -1 };
            if next != *at || state.is_none_or(|state| state.cur_town != town) {
                moves.push((*party, next, town));
            }
        }

        for (party, at, town) in moves {
            self.put_party(party, at, town);
        }
        for (party, prey, far) in &hunts {
            let next = toward(self.now.vm.party_position(*party), &self.now.vm.party_position(*prey), *far);
            self.put_party(*party, next, -1);
        }
        // who was reached
        if self.now.road.peace {
            return None;
        }
        let mut caught = None;
        let mut busy = fighting;
        for (party, prey, _) in hunts {
            let vm = &self.now.vm;
            if busy.contains(&party) || busy.contains(&prey) || away(&vm.party_position(party), &vm.party_position(prey)) > 1.0 {
                continue;
            }
            if prey == 0 {
                caught = caught.or(Some(party));
                continue;
            }
            busy.extend([party, prey]);
            self.now.road.battles.push((prey, party));
            for (one, other, side) in [(prey, party, 0), (party, prey, 1)] {
                let state = self.vm().party_state_mut(one);
                (state.battle_opponent, state.battle_side) = (other, Some(side));
            }
        }
        if let Some(party) = caught {
            self.now.road.calm.insert(party, hours + CALM);
        }
        caught
    }

    /// An hour of every battle between two parties, as the module's own script reckons it.
    pub(super) fn battles(&mut self) {
        if self.now.road.battles.is_empty() {
            return;
        }
        let world = Rc::clone(&self.world);
        for (defender, attacker) in std::mem::take(&mut self.now.road.battles) {
            let vm = &self.now.vm;
            let there = |party: i64| vm.parties.contains(&party) && vm.party_states.get(&party).is_some_and(|state| state.battle_opponent >= 0);
            let on = there(defender) && there(attacker);
            let hours = vm.current_hours;
            if on && [defender, attacker].iter().any(|party| vm.party_states.get(party).is_some_and(|state| state.next_battle_simulation_time > hours)) {
                self.now.road.battles.push((defender, attacker));
                continue;
            }
            let mut over = !on;
            if on {
                self.listen();
                // ti_simulate_battle (header_triggers.py)
                for trigger in world.triggers.iter().filter(|trigger| trigger.check == -5.0) {
                    self.vm().trigger_params = vec![defender, attacker];
                    self.run(&trigger.name, &trigger.consequence);
                }
                self.vm().trigger_result = 0;
                let known = world.ids.contains_key("script_game_event_simulate_battle") && self.call("game_event_simulate_battle", &[defender, attacker]);
                over = !known || self.now.vm.trigger_result == 1;
            }
            let empty = |play: &Play, party: i64| play.now.vm.parties.contains(&party) && !play.is_static(party) && heads(&play.now.vm, party) <= 0;
            over |= empty(self, defender) || empty(self, attacker);
            if !over {
                self.now.road.battles.push((defender, attacker));
                continue;
            }
            for party in [defender, attacker] {
                if self.now.vm.parties.contains(&party) {
                    self.vm().party_state_mut(party).battle_opponent = -1;
                }
            }
            if on && world.ids.contains_key("script_game_event_battle_end") {
                self.call("game_event_battle_end", &[defender, attacker]);
            }
            for party in [defender, attacker] {
                if empty(self, party) {
                    let _ = self.vm().run_ops(&[Op::new("remove_party", vec![Arg::Int(party)])]);
                }
            }
        }
    }

    /// Whether the player stands where others can catch them.
    pub(super) fn stand(&mut self, party: i64) {
        self.now.road.open = !self.is_static(party);
    }

    /// Rides to a place or a party, hour by hour; others may catch the player on the way.
    pub(super) fn ride_to(&mut self, party: i64) {
        let name = self.now.vm.party_names.get(&party).cloned().unwrap_or_default();
        self.now.road.open = true;
        for hours in 0..1000 {
            if !self.now.vm.parties.contains(&party) {
                return self.say(format!("{name} is not there any more."));
            }
            let (at, to) = (self.now.vm.party_position(0), self.now.vm.party_position(party));
            if away(&at, &to) <= 0.5 {
                self.say(format!("You reach {name} after {hours} hours."));
                return self.meet(party, false);
            }
            let next = toward(at, &to, speed(&self.now.vm, 0));
            let vm = self.vm();
            vm.set_party_position(0, next);
            vm.advance_game_hours(1);
            self.hour();
            if self.stopped.is_some() {
                return;
            }
            if !matches!(self.now.screen, Screen::Map) {
                return self.say(format!("(stopped on the way to {name}, after {} hours)", hours + 1));
            }
        }
        self.say(format!("You do not catch up with {name}."));
    }
}
