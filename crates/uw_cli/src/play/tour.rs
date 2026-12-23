//! The robot's second look at what is the modder's own: fights and scenes are played through and not only won or lost,
//! quests are finished and run out of time, screens nothing led to are opened, and days pass where the most was done
//! before. Everything here is typed like a player's commands, so whatever goes wrong can be done again in `uw play`.

use super::robot::{Kept, Mine, Robot, FOUGHT, QUESTED, SCREENED, SEASONED};
use super::*;

/// Ways into the same scene that are played: with what was chosen before it, a scene may be another one.
const ENTRIES: usize = 2;
/// Keys of a mission that are tried, and enemies that are struck down one by one.
const KEYS: usize = 12;
const FOES: usize = 12;
/// Seconds a scene is watched for a timer that waits long.
const LONGEST: i64 = 180;
/// Commands typed to see where the menu behind a played scene leads.
const BEHIND: usize = 80;
/// Lives that are gone on with for days and days.
const SEASONS: usize = 8;
/// Days a quest is waited for, when it has more.
const PATIENCE: i64 = 60;
/// The slot the game keeps a quest's days in (`slot_quest_expiration_days`, module_constants.py).
const DAYS_LEFT: i64 = 23;

/// What is played here: the modder's own, by number.
#[derive(Default)]
pub(super) struct Own {
    /// Mission -> its commands: which keys it asks about, and how long its longest timer waits.
    missions: BTreeMap<usize, (Vec<String>, i64)>,
    /// Quest -> its bare name.
    quests: BTreeMap<i64, String>,
    /// Quests with procedures of their own.
    living: BTreeSet<i64>,
    /// Screens a player opens; those that lie over a scene are left to it.
    screens: Vec<String>,
    /// Timers of the map, by the name they run under, and the hours between two looks.
    timers: Vec<(String, i64)>,
    /// The first moments a mission was about to begin, and a quest was running.
    entries: BTreeMap<usize, Vec<(State, Vec<String>)>>,
    running: BTreeMap<i64, (State, Vec<String>)>,
}

impl Own {
    pub(super) fn of(atlas: &Atlas, records: &BTreeMap<String, Vec<Json>>, mine: &Mine, play: &Play) -> Own {
        let world = &play.world;
        let named = |table: &str| world.names.get(table).into_iter().flatten().enumerate().filter(|(_, name)| mine.records.contains(*name)).map(|(at, name)| (at, name.clone())).collect::<Vec<_>>();
        let known: BTreeSet<&str> = atlas.tables.get("quests").into_iter().flat_map(|table| &table.entries).filter_map(|entry| entry.name.as_deref()).collect();
        let quests: BTreeMap<i64, String> = named("quests").into_iter().map(|(at, name)| (at as i64, name.trim_start_matches("qst_").to_owned())).filter(|(_, name)| !known.contains(name.as_str())).collect();
        // `prsntf_read_only` (header_presentations.py)
        let over = |at: usize| records.get("presentations").and_then(|list| list.get(at)).and_then(items).is_some_and(|fields| int(fields.get(1)) & 2 != 0);
        let hours = |record: &Json| float(items(record).and_then(|fields| fields.first()));
        Own {
            missions: named("mission_templates").into_iter().map(|(at, _)| (at, asks(play, at))).collect(),
            living: quests.iter().filter(|(_, name)| blocks::lives(&mine.records, name)).map(|(at, _)| *at).collect(),
            quests,
            screens: named("presentations").into_iter().filter(|(at, _)| !over(*at)).map(|(_, name)| name).collect(),
            timers: blocks::own_timers(records, mine).into_iter().map(|(name, _, record)| (name, hours(record))).filter(|(_, hours)| *hours >= 0.0).map(|(name, hours)| (name, hours.ceil() as i64)).collect(),
            ..Own::default()
        }
    }
}

/// The keys a mission's blocks and the procedures they call ask about, as they are typed, and the seconds after which
/// each of its timers has had its turn.
fn asks(play: &Play, mission: usize) -> (Vec<String>, i64) {
    let Some(template) = play.world.missions.get(mission) else { return (Vec::new(), 0) };
    let mut keys = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut left: Vec<Block> = template.triggers.iter().flat_map(|trigger| [Arc::clone(&trigger.condition), Arc::clone(&trigger.consequence)]).collect();
    left.reverse();
    while let Some(block) = left.pop() {
        for op in block.iter() {
            let prefix = match op.name.as_str() {
                "key_clicked" | "key_is_down" => "key_",
                "game_key_clicked" | "game_key_is_down" => "gk_",
                "call_script" => {
                    if let Some(Arg::Name(script)) = op.args.first()
                        && seen.insert(script.clone())
                        && let Some(ops) = play.now.vm.scripts.get(script.trim_start_matches("script_"))
                    {
                        left.push(Arc::clone(ops));
                    }
                    continue;
                }
                _ => continue,
            };
            let Some(Arg::Int(code)) = op.args.first() else { continue };
            let name = play.world.atlas.constants.iter().find(|constant| constant.name.starts_with(prefix) && constant.value.as_i64() == Some(*code)).map(|constant| constant.name.clone());
            keys.extend(name.filter(|name| !keys.contains(name)));
        }
    }
    let long = template.triggers.iter().filter(|trigger| trigger.check >= 0.0).map(|trigger| trigger.check + trigger.delay).fold(0.0, f64::max);
    (keys, (long * 2.0).ceil() as i64)
}

/// Puts a variable behind each question of an own screen for the thing that was used, and behind the clock of each of
/// its timers: when it is 1, that block ran. The variables, and what each stands for: `prsnt_bank click 0`.
pub(super) fn mark(play: &mut Play) -> Vec<(String, String)> {
    let world = Rc::clone(&play.world);
    let mut out = Vec::new();
    for (id, triggers) in play.vm().presentations.iter_mut() {
        let name = world.names.get("presentations").and_then(|names| names.get(*id as usize)).cloned().unwrap_or_default();
        let asked = triggers.on_event_state_change.iter().find_map(|op| match op.args.first() {
            Some(Arg::Local(object)) if op.name == "store_trigger_param_1" => Some(object.clone()),
            _ => None,
        });
        let click = |op: &Op| op.name == "eq" && matches!((op.args.first(), &asked), (Some(Arg::Local(object)), Some(asked)) if object == asked);
        // `if ledgerEvery0 > 0 then` (uw_core::pascal::screens)
        let time = |op: &Op| {
            let clock = |name: &str| name.rsplit_once("_every").is_some_and(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
            op.name == "gt" && matches!(op.args.as_slice(), [Arg::Global(name), Arg::Int(0)] if clock(name))
        };
        let mut put = |ops: &mut Vec<Op>, what: &str, asks: &dyn Fn(&Op) -> bool| {
            let mut n = 0;
            for op in std::mem::take(ops) {
                let here = asks(&op) && !op.neg && !op.this_or_next;
                ops.push(op);
                if here {
                    let variable = format!("$uw_mark_{id}_{what}_{n}");
                    ops.push(Op::new("assign", vec![Arg::Global(variable.clone()), Arg::Int(1)]));
                    out.push((variable, format!("{name} {what} {n}")));
                    n += 1;
                }
            }
        };
        put(&mut triggers.on_event_state_change, "click", &click);
        put(&mut triggers.on_run, "time", &time);
    }
    out
}

impl Robot {
    /// Looks what the last command did for the modder's own, and keeps the moments that are gone on from later.
    pub(super) fn notice(&mut self) {
        for (variable, name) in &self.marks {
            if !self.walk.did.contains(name) && self.play.now.vm.global(variable) != 0 {
                self.walk.did.insert(name.clone());
            }
        }
        if let Screen::Scene { mission: Some(mission), .. } = self.play.now.screen
            && self.play.now.fight.is_none()
            && self.own.missions.contains_key(&mission)
        {
            let ways = self.own.entries.entry(mission).or_default();
            if ways.len() < ENTRIES && !ways.iter().any(|(_, way)| *way == self.steps) {
                ways.push((self.play.now.clone(), self.steps.clone()));
            }
        }
        for (quest, name) in &self.own.quests {
            let vm = &self.play.now.vm;
            let active = vm.quest_active.contains(quest);
            if active && !self.own.running.contains_key(quest) {
                self.own.running.insert(*quest, (self.play.now.clone(), self.steps.clone()));
            }
            if active && vm.slot(SlotSpace::Quest, *quest, DAYS_LEFT) > 0 {
                self.walk.dated.insert(name.clone());
            }
            let ran = |what: &str| self.own.living.contains(quest) && self.watch.has_run(&format!("script_{name}_quest_{what}"));
            for (holds, what) in [(active || ran("begun"), "begins"), (vm.quest_succeeded.contains(quest) || ran("done"), "is finished"), (vm.quest_failed.contains(quest) || ran("lost"), "fails")] {
                if holds {
                    self.walk.did.insert(format!("quest {name} {what}"));
                }
            }
        }
    }

    fn became(&self, quest: &str, what: &str) -> bool {
        self.walk.did.contains(&format!("quest {quest} {what}"))
    }

    fn back_to(&mut self, (state, way): &(State, Vec<String>)) {
        self.play.now = state.clone();
        self.steps.clone_from(way);
    }

    /// Plays every own mission through: standing still, with its keys, striking, being struck.
    pub(super) fn fights(&mut self) {
        let entries = std::mem::take(&mut self.own.entries);
        for (mission, ways) in &entries {
            let (keys, long) = self.own.missions[mission].clone();
            for way in ways {
                for play in plays(&keys, long) {
                    if self.late(FOUGHT) {
                        self.not_reached("some of the fights and scenes");
                        return;
                    }
                    self.back_to(way);
                    for command in &play {
                        if !matches!(self.play.now.screen, Screen::Scene { .. }) {
                            break;
                        }
                        if command.starts_with("hit enemy") && self.play.value("enemies") == Ok(0) {
                            continue;
                        }
                        self.act(command);
                    }
                    if !matches!(self.play.now.screen, Screen::Scene { .. } | Screen::Map) {
                        self.behind();
                    }
                }
            }
        }
    }

    /// What the menus offer after something was played through; only the nearest of it.
    fn behind(&mut self) {
        let (most, depth, taken) = (self.most, self.depth, std::mem::take(&mut self.taken));
        let (cut, late) = (self.walk.cut, self.until_doors);
        (self.most, self.depth, self.until_doors) = (self.walk.steps + BEHIND, 2, false);
        self.explore(0);
        (self.most, self.depth, self.taken, self.walk.cut, self.until_doors) = (most, depth, taken, cut, late);
    }

    /// Ends each own quest in the ways the walk did not: finished by its own procedure, and left until its days are over.
    pub(super) fn quests(&mut self, kept: &[Kept]) {
        for (quest, name) in self.own.quests.clone() {
            if !self.own.running.contains_key(&quest) && self.own.living.contains(&quest) {
                // nothing led to it: begun by its name, where the most was done before
                if let Some((state, way, ..)) = kept.iter().max_by_key(|(.., done)| done.len()) {
                    self.back_to(&(state.clone(), way.clone()));
                    self.home();
                    self.walk.forced.insert(name.clone());
                    self.act(&format!("run {name}_quest_start -1"));
                }
            }
            let Some(running) = self.own.running.get(&quest).cloned() else { continue };
            if self.late(QUESTED) {
                self.not_reached("the ends of some quests");
                return;
            }
            if !self.own.living.contains(&quest) {
                continue;
            }
            if !self.became(&name, "is finished") {
                self.back_to(&running);
                self.home();
                self.act(&format!("run {name}_quest_finish"));
                self.home();
            }
            let days = running.0.vm.slot(SlotSpace::Quest, quest, DAYS_LEFT);
            if days > 0 && !self.became(&name, "fails") {
                self.back_to(&running);
                self.days_pass(days + 1, QUESTED);
            }
            if !self.became(&name, "fails") {
                self.back_to(&running);
                self.home();
                self.act(&format!("run {name}_quest_fail"));
                self.home();
            }
        }
    }

    /// Opens every own screen that was not met on the way.
    pub(super) fn screens(&mut self, kept: &[Kept]) {
        for screen in self.own.screens.clone() {
            let shown = self.play.log.as_ref().is_some_and(|log| log.did.contains(&screen));
            let Some((state, way, ..)) = kept.first().filter(|_| !shown) else { continue };
            if self.late(SCREENED) {
                self.not_reached("some screens no way was found to");
                return;
            }
            self.back_to(&(state.clone(), way.clone()));
            self.walk.doors.insert(screen.clone());
            self.act(&format!("do start_presentation {screen}"));
            self.behind();
        }
    }

    /// Lets the days pass where the most was done before: what waits for time and for something the player did.
    pub(super) fn seasons(&mut self, mut kept: Vec<Kept>, days: i64) {
        for season in 0..SEASONS {
            let ran = |name: &String| self.play.log.as_ref().is_some_and(|log| log.did.contains(name));
            let waits: Vec<i64> = self.own.timers.iter().filter(|(name, _)| !ran(name)).map(|(_, hours)| *hours).collect();
            // once more than needed: that everything ran once does not mean that nothing goes wrong later
            if self.own.timers.is_empty() || (season > 1 && waits.is_empty()) {
                return;
            }
            if self.late(SEASONED) {
                if !waits.is_empty() {
                    self.not_reached("some of the days after what was done before");
                }
                return;
            }
            let running = |state: &State| self.own.quests.keys().filter(|quest| state.vm.quest_active.contains(quest)).count();
            let Some(best) = (0..kept.len()).max_by_key(|at| (running(&kept[*at].0) + kept[*at].3.len(), *at)) else { return };
            let (state, way, ..) = kept.swap_remove(best);
            self.back_to(&(state, way));
            let longest = self.own.timers.iter().map(|(_, hours)| hours / 24 + 1).max().unwrap_or(1);
            self.days_pass(longest.clamp(3, days.max(3)), SEASONED);
        }
    }

    /// Some days pass on the map; what opens meanwhile is left by its last choice.
    fn days_pass(&mut self, days: i64, part: u32) {
        self.home();
        let until = self.play.now.vm.current_hours + days.min(PATIENCE) * 24;
        let mut stood = 0;
        while self.play.now.vm.current_hours < until && stood < 3 && !self.late(part) {
            let before = self.play.now.vm.current_hours;
            let left = (until - before + 23) / 24;
            self.act(&format!("wait {} days", left.min(5)));
            self.home();
            stood = if self.play.now.vm.current_hours > before { 0 } else { stood + 1 };
        }
    }
}

/// The ways a mission is played.
fn plays(keys: &[String], long: i64) -> Vec<Vec<String>> {
    let keys = &keys[..keys.len().min(KEYS)];
    let own = |lines: &[&str]| lines.iter().map(|line| (*line).to_owned()).collect::<Vec<String>>();
    let long = long.clamp(10, LONGEST);
    let pressed = |keys: &[String]| keys.iter().flat_map(|key| [format!("press {key}"), format!("hold {key} 3 seconds"), "wait 2 seconds".to_owned()]).collect::<Vec<_>>();
    let mut out = vec![
        // nothing at all is done
        own(&["wait 5 seconds", &format!("wait {long} seconds"), "wait 30 seconds"]),
        // it is fought out
        own(&["fight", "wait 20 seconds"]),
        // the enemies fall one by one, and time passes after it
        std::iter::repeat_n("hit enemy 1000".to_owned(), FOES).chain(own(&["wait 20 seconds", &format!("wait {long} seconds")])).collect(),
        // hurt first, then down
        own(&["hit player 10", "wait 2 seconds", "fight 5 seconds", "hit player 1000", "wait 20 seconds"]),
        // the ways out
        own(&["press tab", "answer no", "wait 2 seconds", "press tab", "answer yes", "wait 10 seconds"]),
        own(&["press inventory_window", "wait 1 seconds", "press escape", "wait 1 seconds"]),
    ];
    if !keys.is_empty() {
        // each key at the beginning, when hurt, and after some time
        out.push(pressed(keys));
        out.push(own(&["hit player 15"]).into_iter().chain(pressed(keys)).chain(own(&["hit enemy 5"])).collect());
        out.push(own(&["wait 30 seconds"]).into_iter().chain(pressed(keys)).collect());
        // each while it is fought, and the others while it is down
        for key in keys {
            let others = keys.iter().filter(|other| *other != key).map(|other| format!("press {other}"));
            out.push([format!("hold {key}"), "fight 10 seconds".to_owned()].into_iter().chain(others).chain([format!("release {key}"), "wait 10 seconds".to_owned()]).collect());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mission_is_played_with_its_keys_and_without_them() {
        assert_eq!(plays(&[], 0).len(), 6);
        let all = plays(&["key_f".to_owned(), "gk_jump".to_owned()], 400);
        assert_eq!(all.len(), 11);
        assert_eq!(all[0][1], "wait 180 seconds");
        assert_eq!(all[9], ["hold key_f", "fight 10 seconds", "press gk_jump", "release key_f", "wait 10 seconds"]);
    }
}
