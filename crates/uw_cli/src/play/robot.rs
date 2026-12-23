//! `uw test [folder]`: a robot plays the project by itself and says what it broke.
//!
//! It walks through every menu, choice, line of talk and place it can get to, and lets days pass. The game the
//! project stands on is walked the same way: what goes wrong there too is not the modder's doing and is left out.
//! Everything found comes with the file and line it is written in, and the commands of `uw play` that lead there.
//!
//! `*.play` files in the project are the modder's own tests: lists of the same commands, with `expect` lines.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use uw_sim::watch::Watch;

use super::*;

const USAGE: &str = "usage: uw test [folder] [--days <n>] [--steps <n>] [--seconds <n>] [--seed <n>] [--all] [--atlas <atlas.json>]
  --days <n>    how many days pass on the map (30)
  --steps <n>   how many choices the robot may make (20000)
  --seconds <n> how long it may play (120)
  --all         also what goes wrong in records you did not touch, and every place the robot did not reach";

/// How often the same choice is made, each time it is met in another place.
const AGAIN: usize = 2;
/// How far the robot goes before it turns back: near things first, so that the way to a problem is short.
const DEPTHS: [usize; 3] = [3, 10, 40];
/// A choice that gives gold this many times in a row, for nothing, never stops giving.
const FREE: usize = 5;
/// Gold for the walk of a player who can pay for everything.
const RICH: i64 = 100_000;
/// Commands the robot types while it lives on with what it has, and how many of them may bring nothing new.
const LIVES: usize = 6_000;
const DULL: usize = 2_000;
/// Commands of one life before the robot goes back to a place it knows.
const LIFE: usize = 25;
/// Time for making the way to one problem shorter.
const SHORTEN: Duration = Duration::from_secs(10);
/// How long the robot plays when nobody says, in seconds, and the parts of that (in hundredths) after which it goes
/// from one way of looking to the next, so that each gets its turn.
const SECONDS: usize = 120;
const EXPLORED: u32 = 45;
const DOORS: u32 = 55;
const LIVED: u32 = 65;
/// The rest is for shortening the ways, and for trying what was found in the game without the mod.
const DAYS: u32 = 78;
/// How often it says how far it is.
const WORD: Duration = Duration::from_secs(10);

/// One thing that went wrong.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct Find {
    message: String,
    /// The record that began, then every script called from there.
    path: Vec<String>,
    steps: Vec<String>,
    end: End,
}

/// What shows that a shorter way ends in the same thing.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
enum End {
    /// The same problem is written down.
    Found,
    /// This menu is open.
    At(usize),
    /// The menu is open again, with more gold.
    Richer(usize),
}

/// An operation -> the ways it was run ([`uw_sim::host::Missed`]).
type Ways = BTreeMap<String, BTreeSet<Vec<String>>>;

/// What one walk through a module brought back.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
struct Walk {
    /// As `missed`, for what works on a rough model.
    #[serde(default)]
    rough: Ways,
    /// What the time was too short for.
    #[serde(default)]
    late: Vec<String>,
    /// By [`key`].
    finds: BTreeMap<String, Find>,
    /// `mnu_camp option rest`
    picked: BTreeSet<String>,
    ran: BTreeSet<String>,
    /// Lines of talk by [`talk_key`](uw_decomp::project::load::talk_key).
    said: BTreeSet<String>,
    heavy: BTreeMap<String, usize>,
    /// Operations whose effect the simulator does not have, and the ways they were run.
    missed: uw_sim::host::Missed,
    /// Menus the robot opened by their name, because nothing led to them.
    doors: BTreeSet<String>,
    days: i64,
    parties: (usize, usize),
    steps: usize,
    /// It had to stop before it was through.
    cut: bool,
}

/// The number of a line of talk moves when another one comes in front of it.
fn bare(record: &str) -> String {
    match record.strip_prefix("dialog line ").and_then(|rest| rest.split_once(' ')) {
        Some((_, states)) => format!("talk {states}"),
        None => record.to_owned(),
    }
}

fn key(record: &str, message: &str) -> String {
    format!("{}: {message}", bare(record))
}

/// A choice: a menu's option, an answer, or the end of a scene.
type Edge = (u8, usize, usize);

struct Robot {
    play: Play,
    steps: Vec<String>,
    walk: Walk,
    taken: HashMap<Edge, usize>,
    /// Menu -> the menus its choices lead to; `None` is out of it.
    ways: BTreeMap<usize, BTreeSet<Option<usize>>>,
    /// Menus with a choice that was not made to its end.
    open: BTreeSet<usize>,
    /// How each menu was first come to.
    first: BTreeMap<usize, Vec<String>>,
    depth: usize,
    most: usize,
    /// The first look around has less time than the doors after it.
    until_doors: bool,
    begun: Instant,
    limit: Duration,
    /// When it last said how far it is; `None` keeps it silent.
    word: Option<Instant>,
}

impl Robot {
    /// Is this part (in hundredths) of the time gone?
    fn late(&self, part: u32) -> bool {
        self.begun.elapsed() >= self.limit * part / 100
    }

    fn not_reached(&mut self, what: &str) {
        self.walk.cut = true;
        if !self.walk.late.iter().any(|said| said == what) {
            self.walk.late.push(what.to_owned());
        }
    }

    /// Types one command and writes down what went wrong with it.
    fn act(&mut self, command: &str) {
        self.steps.push(command.to_owned());
        self.walk.steps += 1;
        // a command that cannot be done is the robot's mistake, not the module's
        let _ = self.play.command(command.split("   ").next().unwrap_or(command));
        self.look();
        self.how_far();
    }

    fn how_far(&mut self) {
        if self.word.is_some_and(|last| last.elapsed() >= WORD) {
            self.word = Some(Instant::now());
            eprintln!("  ... {:.0} of at most {} s: {} things tried", self.begun.elapsed().as_secs_f64(), self.limit.as_secs(), self.walk.steps);
        }
    }

    fn look(&mut self) {
        if self.play.heard.contains("<no string") {
            self.play.wrong("texts", "a text that is not there is shown".to_owned());
        }
        if self.play.now.vm.troop_gold.get(&0).is_some_and(|gold| *gold < 0) {
            self.found_here("the player's gold goes below zero");
            self.play.now.vm.troop_gold.insert(0, 0);
            self.play.now.seen.gold = 0;
        }
        self.play.now.seen.problems = 0;
        let Some(host) = self.play.now.vm.host.as_mut() else { return };
        let problems = std::mem::take(&mut host.problems);
        for (op, ways) in std::mem::take(&mut host.unmodelled).into_iter().chain(std::mem::take(&mut host.recorded)) {
            self.walk.missed.entry(op).or_default().extend(ways);
        }
        for (op, ways) in std::mem::take(&mut host.rough) {
            self.walk.rough.entry(op).or_default().extend(ways);
        }
        for problem in problems {
            self.find(problem.record, problem.message, problem.path, End::Found);
        }
    }

    fn find(&mut self, record: String, message: String, path: Vec<String>, end: End) {
        let steps = &self.steps;
        self.walk.finds.entry(key(&record, &message)).or_insert_with(|| Find { message, path, steps: steps.clone(), end });
    }

    /// Something wrong with what the last choice did.
    fn found_here(&mut self, message: &str) {
        let host = self.play.now.vm.host.as_ref();
        let record = host.and_then(|host| host.context.first().cloned()).unwrap_or_default();
        self.find(record.clone(), message.to_owned(), vec![record], End::Found);
    }

    /// What can be done now: the choice, the command that does it, and what it says.
    fn choices(&self) -> Vec<(Edge, String)> {
        let said = |n: usize, text: &str| {
            let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(70).collect();
            format!("{}   # {text}", n + 1)
        };
        match &self.play.now.screen {
            Screen::Map => Vec::new(),
            Screen::Menu { id, options } => {
                let menu = &self.play.world.menus[*id];
                options.iter().enumerate().map(|(n, at)| ((0, *id, *at), said(n, &self.play.shown(&menu.options[*at].text)))).collect()
            }
            Screen::Talk { options, .. } => options.iter().enumerate().map(|(n, (line, _, text))| ((1, *line, 0), said(n, text))).collect(),
            Screen::Scene { mission, .. } => {
                let mission = mission.map_or(0, |id| id + 1);
                ["win", "lose", "leave"].iter().enumerate().map(|(n, word)| ((2, mission, n), (*word).to_owned())).collect()
            }
            Screen::Drawn { parts, .. } => {
                let id = self.play.now.vm.current_presentation.map_or(0, |id| id as usize);
                let mut all: Vec<_> = parts.iter().enumerate().map(|(n, part)| ((3, id, n), said(n, &part.said))).collect();
                all.push(((3, id, usize::MAX), "leave".to_owned()));
                all
            }
        }
    }

    fn menu(&self) -> Option<usize> {
        if let Screen::Menu { id, .. } = self.play.now.screen { Some(id) } else { None }
    }

    fn stuck(&mut self, here: Option<usize>, nothing: bool) {
        if let (Some(id), true) = (here, nothing) {
            let name = self.play.world.menus[id].name.clone();
            self.find(name.clone(), "no choice can be made here: the player cannot go on".to_owned(), vec![name], End::At(id));
            // said once is enough
            self.ways.entry(id).or_default().insert(None);
        }
    }

    /// Plays on with what it has got instead of taking every choice back: some things wait for what was bought,
    /// said or agreed on elsewhere. Each time something of the modder's is met for the first time the game is kept,
    /// and later lives begin there. `lines` holds the places of the modder's lines of talk.
    /// `scripts`: the modder's own `*.play` files; what they reach is a place to go on from.
    fn lives(&mut self, mine: &Mine, lines: &BTreeSet<usize>, seed: u64, settled: &State, way: &[String], scripts: &[String], new_game: &State) {
        self.play.now = settled.clone();
        self.steps = way.to_vec();
        self.act(&format!("set gold {RICH}"));
        let everywhere = self.beginnings(mine);
        let known: BTreeSet<i64> = self.play.now.vm.parties.iter().copied().collect();
        if everywhere.is_empty() || (mine.options.is_empty() && lines.is_empty()) {
            return;
        }
        let mut dice = seed | 1;
        let mut roll = move |sides: usize| {
            // xorshift64*
            dice ^= dice >> 12;
            dice ^= dice << 25;
            dice ^= dice >> 27;
            (dice.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % sides.max(1)
        };
        // the game, the way to it, how often a life began there, and what of the modder's was chosen on the way
        let mut kept = vec![(self.play.now.clone(), self.steps.clone(), 0_usize, BTreeSet::<Edge>::new())];
        let mut many: BTreeMap<usize, usize> = BTreeMap::new();
        for script in scripts {
            self.play.now = new_game.clone();
            self.steps.clear();
            for line in script.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with("expect") && *line != "quit") {
                let begun = self.play.now.screen.clone();
                self.act(line);
                // a menu they leave was a place where something else could be chosen
                if !matches!(begun, Screen::Map) {
                    kept.push((self.play.now.clone(), self.steps.clone(), 0, BTreeSet::new()));
                }
            }
            kept.push((self.play.now.clone(), self.steps.clone(), 0, BTreeSet::new()));
        }
        // where something of the modder's could be chosen
        let mut good: Vec<String> = Vec::new();
        let mut made: HashMap<Edge, usize> = HashMap::new();
        let mut met: BTreeSet<Edge> = BTreeSet::new();
        let (mut typed, mut dull) = (0, 0);
        while typed < LIVES && dull < DULL {
            if self.late(LIVED) {
                return self.not_reached(if typed == 0 { "living on with what was bought, said or agreed on before" } else { "some of living on with what was bought, said or agreed on before" });
            }
            // mostly where the most was done already; else any
            let far = (0..kept.len()).max_by_key(|at| (kept[*at].3.len() * 100 / (3 + kept[*at].2), *at)).unwrap_or_default();
            let from = if roll(3) > 0 { far } else { roll(kept.len()) };
            kept[from].2 += 1;
            self.play.now = kept[from].0.clone();
            self.steps.clone_from(&kept[from].1);
            let mut done = kept[from].3.clone();
            let mut came = String::new();
            for _ in 0..LIFE {
                if self.late(LIVED) {
                    break;
                }
                typed += 1;
                dull += 1;
                let choices = self.choices();
                let here = self.menu();
                self.stuck(here, choices.is_empty());
                let own = |edge: &Edge| match (edge.0, here) {
                    (0, Some(id)) => {
                        let menu = &self.play.world.menus[id];
                        mine.options.contains(&format!("{} option {}", menu.name, menu.options[edge.2].name))
                    }
                    (1, _) => lines.contains(&edge.1),
                    _ => false,
                };
                if choices.is_empty() {
                    if !matches!(self.play.now.screen, Screen::Map) {
                        self.home();
                        continue;
                    }
                    came = match roll(10) {
                        0 => "wait 1 days".to_owned(),
                        // a party that came to be since: the modder's own may be among them
                        1 => match self.play.now.vm.parties.iter().copied().filter(|id| !known.contains(id)).collect::<Vec<_>>() {
                            new if new.is_empty() => "wait 1 days".to_owned(),
                            new => format!("go {}", new[roll(new.len())]),
                        },
                        2..=6 if !good.is_empty() => good[roll(good.len())].clone(),
                        _ => everywhere[roll(everywhere.len())].clone(),
                    };
                    self.act(&came.clone());
                    continue;
                }
                let weigh = |edge: &Edge| {
                    let times = made.get(edge).copied().unwrap_or(0);
                    (if own(edge) { 6_000 } else { 1_000 }) / (1 + times) + 10
                };
                let weights: Vec<usize> = choices.iter().map(|(edge, _)| weigh(edge)).collect();
                if choices.iter().any(|(edge, _)| own(edge)) && !came.starts_with("wait") && !good.contains(&came) {
                    good.push(came.clone());
                }
                let mut at = roll(weights.iter().sum());
                let choice = weights.iter().position(|weight| {
                    let hit = at < *weight;
                    at = at.saturating_sub(*weight);
                    hit
                });
                let (edge, command) = choices[choice.unwrap_or_default()].clone();
                let mine_here = own(&edge);
                let further = mine_here && done.insert(edge);
                let new = mine_here && met.insert(edge);
                *made.entry(edge).or_default() += 1;
                let said = |robot: &Robot| robot.play.log.as_ref().map_or(0, |log| log.said.len());
                let before = said(self);
                self.act(&command);
                let same = many.entry(done.len()).or_default();
                if new || (further && *same < 4) {
                    *same += 1;
                    kept.push((self.play.now.clone(), self.steps.clone(), 0, done.clone()));
                }
                if new || said(self) > before {
                    dull = 0;
                }
            }
        }
    }

    /// Makes every choice there is from here, and every one behind it.
    fn explore(&mut self, depth: usize) {
        let choices = self.choices();
        let here = self.menu();
        if let Some(id) = here {
            let steps = &self.steps;
            self.first.entry(id).or_insert_with(|| steps.clone());
        }
        self.stuck(here, choices.is_empty());
        for (edge, command) in choices {
            if self.late(EXPLORED) && self.until_doors {
                self.not_reached("some choices far into the menus, talks and screens");
                return;
            }
            let times = self.taken.get(&edge).copied().unwrap_or(0);
            if times >= AGAIN {
                continue;
            }
            if depth >= self.depth || self.walk.steps >= self.most {
                self.open.extend(here);
                self.walk.cut |= self.walk.steps >= self.most;
                continue;
            }
            self.taken.insert(edge, times + 1);
            let before = self.play.now.clone();
            let way = self.steps.len();
            self.act(&command);
            if let Some(id) = here {
                let to = self.menu();
                self.ways.entry(id).or_default().insert(to);
                if to == Some(id) && times == 0 {
                    self.free_gold(edge, &before);
                }
            }
            self.explore(depth + 1);
            self.steps.truncate(way);
            self.play.now = before;
        }
    }

    /// Is the choice that was just made one that gives gold for nothing, as often as it is asked?
    fn free_gold(&mut self, edge: Edge, before: &State) {
        if edge.0 != 0 {
            return;
        }
        let gold = |state: &State| state.vm.troop_gold.get(&0).copied().unwrap_or(0);
        let has = |state: &State| {
            let bag: BTreeMap<i64, i64> = state.vm.troop_state(0).inventory.iter().map(|(slot, held)| (*slot, held.item)).collect();
            (bag, state.vm.party_member_stacks.get(&0).cloned(), state.vm.party_prisoner_stacks.get(&0).cloned(), state.vm.current_hours)
        };
        let first = gold(&self.play.now) - gold(before);
        if first <= 0 || has(before) != has(&self.play.now) {
            return;
        }
        let (kept, way) = (self.play.now.clone(), self.steps.clone());
        let mut times = 1;
        while times < FREE {
            let Some((_, command)) = self.choices().into_iter().find(|(other, _)| *other == edge) else { break };
            let had = gold(&self.play.now);
            self.act(&command);
            if gold(&self.play.now) <= had || has(before) != has(&self.play.now) {
                break;
            }
            times += 1;
        }
        self.steps = way;
        if times == FREE {
            let menu_id = edge.1;
            let menu = &self.play.world.menus[menu_id];
            let record = format!("{} option {}", menu.name, menu.options[edge.2].name);
            self.find(record.clone(), format!("gold for nothing: this choice can be made again and again, and gives {first} gold each time"), vec![record], End::Richer(menu_id));
        }
        self.play.now = kept;
    }

    /// Gets back to the map by the last choice of each screen, which is most often the way out.
    fn home(&mut self) {
        for _ in 0..30 {
            match self.play.now.screen {
                Screen::Map => return,
                Screen::Scene { .. } | Screen::Drawn { .. } => self.act("leave"),
                _ => match self.choices().pop() {
                    Some((_, command)) => self.act(&command),
                    None => break,
                },
            }
        }
        self.act("leave");
    }

    /// Everything the player can begin with on the map: `mine` first.
    fn beginnings(&self, mine: &Mine) -> Vec<String> {
        let (world, vm) = (&self.play.world, &self.play.now.vm);
        // the game itself opens these (module_game_menus.py)
        let mut all: Vec<(bool, String)> = ["mnu_camp", "mnu_reports"].iter().filter(|menu| world.ids.contains_key(**menu)).map(|menu| (true, format!("menu {}", world.typed(menu)))).collect();
        let parties = world.names.get("parties").map(Vec::as_slice).unwrap_or_default();
        for id in vm.parties.iter().filter(|id| **id > 0 && !vm.v09.party_disabled.contains(id)) {
            match usize::try_from(*id).ok().and_then(|at| parties.get(at)) {
                Some(name) => all.push((mine.records.contains(name), format!("go {}", world.typed(name)))),
                None => all.push((false, format!("go {id}   # {}", vm.party_names.get(id).cloned().unwrap_or_default()))),
            }
        }
        let speaks: BTreeSet<i64> = world.lines.iter().filter(|line| line.partner & PARTY_TPL == 0 && line.partner & 0xfff != ANYONE).map(|line| (line.partner & 0xfff) as i64).collect();
        for (id, name) in world.names.get("troops").into_iter().flatten().enumerate().skip(1) {
            let id = id as i64;
            if speaks.contains(&id) || vm.hero_troops.contains(&id) {
                all.push((mine.records.contains(name), format!("talk {}", world.typed(name))));
            }
        }
        all.sort_by_key(|(first, _)| !first);
        all.into_iter().map(|(_, command)| command).collect()
    }

    /// Menus no way out of leads to the map, a talk or a scene.
    fn traps(&mut self) {
        let mut out: BTreeSet<usize> = self.ways.iter().filter(|(id, to)| to.contains(&None) || self.open.contains(id)).map(|(id, _)| *id).collect();
        // a menu that was only seen in passing may lead anywhere
        out.extend(self.ways.values().flatten().flatten().filter(|to| !self.ways.contains_key(to)));
        loop {
            let more: Vec<usize> = self.ways.iter().filter(|(id, to)| !out.contains(id) && to.iter().flatten().any(|to| out.contains(to))).map(|(id, _)| *id).collect();
            if more.is_empty() {
                break;
            }
            out.extend(more);
        }
        let inside: Vec<usize> = self.ways.keys().filter(|id| !out.contains(id)).copied().collect();
        for id in inside {
            let name = self.play.world.menus[id].name.clone();
            self.steps = self.first.get(&id).cloned().unwrap_or_default();
            self.find(name.clone(), "no way out: every choice leads back into the same menus".to_owned(), vec![name], End::At(id));
        }
    }

    /// Finds the shortest part of the way that still ends in the same thing. `start` steps lead to `settled`.
    fn shorten(&mut self, find: &Find, name: &str, settled: &State, start: &[String]) -> Vec<String> {
        let Some(mut way) = find.steps.strip_prefix(start).map(<[String]>::to_vec) else { return find.steps.clone() };
        let mut tries = 0;
        let begun = Instant::now();
        // where only the place counts, any step can go; else the last one is where it happens
        let last = usize::from(!matches!(find.end, End::At(_)));
        let mut length = way.len().saturating_sub(last);
        while length > 0 && tries < 150 && begun.elapsed() < SHORTEN && !self.late(85) {
            let at = (0..=way.len() - last - length).find(|at| {
                tries += 1;
                let shorter: Vec<String> = way[..*at].iter().chain(&way[at + length..]).cloned().collect();
                self.leads_to(&shorter, name, find.end, settled)
            });
            match at {
                Some(at) => {
                    way.drain(at..at + length);
                    length = way.len().saturating_sub(last);
                }
                None => length -= 1,
            }
        }
        start.iter().cloned().chain(way).collect()
    }

    fn leads_to(&mut self, way: &[String], name: &str, end: End, settled: &State) -> bool {
        self.play.now = settled.clone();
        let known = std::mem::take(&mut self.walk.finds);
        let there = way.iter().all(|command| {
            // a choice means its words, not its number
            let (number, words) = command.split_once("   # ").unwrap_or((command, ""));
            let same = words.is_empty() || number.starts_with("go ") || self.choices().iter().any(|(_, choice)| choice == command);
            if same {
                self.act(command);
            }
            same
        });
        let found = std::mem::replace(&mut self.walk.finds, known);
        let gold = |state: &State| state.vm.troop_gold.get(&0).copied().unwrap_or(0);
        there
            && match end {
                End::Found => found.contains_key(name),
                End::At(menu) => self.menu() == Some(menu),
                End::Richer(menu) => self.menu() == Some(menu) && gold(&self.play.now) > gold(settled) && !way.iter().any(|step| step.starts_with("set gold")),
            }
    }

    /// Opens every menu that was not met on the way, from in front of a town: what waits behind a war, a siege or a
    /// quest is seen too, though not as it would be then. The game without the mod shows what comes of that alone.
    fn doors(&mut self, settled: &State, way: &[String]) {
        let world = Rc::clone(&self.play.world);
        let center = world.names.get("parties").into_iter().flatten().find(|name| name.starts_with("p_town_"));
        self.play.now = settled.clone();
        self.steps = way.to_vec();
        self.act(&format!("set gold {RICH}"));
        if let Some(center) = center {
            self.act(&format!("go {}", world.typed(center)));
        }
        let (there, way) = (self.play.now.clone(), self.steps.clone());
        self.depth = DEPTHS[0];
        self.most += self.most / 2;
        for (id, menu) in world.menus.iter().enumerate() {
            if self.ways.contains_key(&id) || self.walk.steps >= self.most {
                continue;
            }
            if self.late(DOORS) {
                self.not_reached("some menus no way was found to");
                break;
            }
            self.walk.doors.insert(menu.name.clone());
            self.act(&format!("menu {}", world.typed(&menu.name)));
            self.explore(0);
            self.steps.clone_from(&way);
            self.play.now = there.clone();
        }
    }

    fn days(&mut self, days: i64) {
        self.walk.parties.0 = self.play.now.vm.parties.len();
        while self.walk.days < days {
            if self.late(DAYS) {
                self.not_reached(&format!("the days after day {} of {days}", self.walk.days));
                break;
            }
            self.how_far();
            let hours = self.play.now.vm.current_hours;
            self.steps = vec![format!("wait {} days", hours / 24 + 1)];
            let way = self.steps.clone();
            let _ = self.play.command("wait 1 days");
            self.look();
            self.home();
            self.steps = way;
            // a screen that opened stopped the clock
            if self.play.now.vm.current_hours <= hours {
                self.play.now.vm.advance_game_hours(1);
            }
            self.walk.days = self.play.now.vm.current_hours / 24;
        }
        self.walk.parties.1 = self.play.now.vm.parties.len();
    }
}

/// The records the modder wrote or changed, by their full names (`trp_x`, `mnu_x`, `script_x`).
#[derive(Debug, Default)]
pub(super) struct Mine {
    pub(super) records: BTreeSet<String>,
    /// Lines of talk, by what they say.
    lines: BTreeSet<String>,
    /// `mnu_camp option rest`, the new ones only.
    options: BTreeSet<String>,
}

impl Mine {
    pub(super) fn of(atlas: &Atlas, records: &BTreeMap<String, Vec<Json>>) -> Mine {
        let mut mine = Mine::default();
        for (table, list) in records {
            let native: &[uw_atlas::Entry] = atlas.tables.get(table).map(|table| table.entries.as_slice()).unwrap_or_default();
            if table == "dialogs" {
                // a number in a line moves with the records it means: only what is said, asked and done tells
                let known: BTreeSet<String> = native.iter().map(|entry| talk(&entry.value)).collect();
                mine.lines.extend(list.iter().filter(|line| !known.contains(&talk(line))).map(uw_decomp::project::load::talk_key));
                continue;
            }
            if table == "simple_triggers" || table == "triggers" {
                let known: BTreeSet<String> = native.iter().map(|entry| entry.value.to_string()).collect();
                mine.records.extend(list.iter().map(Json::to_string).filter(|one| !known.contains(one)));
                continue;
            }
            let Some(prefix) = prefix_of(atlas, table) else { continue };
            let known: HashMap<&str, &Json> = native.iter().filter_map(|entry| Some((items(&entry.value)?.first()?.as_str()?, &entry.value))).collect();
            // two records of the game may share a name
            let doubled: BTreeSet<String> = native.iter().filter(|entry| entry.dup.is_some()).map(|entry| entry.value.to_string()).collect();
            for record in list {
                let Some(name) = items(record).and_then(|fields| fields.first()).and_then(Json::as_str) else { continue };
                let was = known.get(name);
                if was.is_some_and(|was| *was == record) || doubled.contains(&record.to_string()) {
                    continue;
                }
                let full = format!("{prefix}{}", identifier(name));
                if table == "menus" {
                    let options = |menu: &Json| -> Vec<String> {
                        let list = items(menu).and_then(|fields| items(fields.get(5)?)).cloned().unwrap_or_default();
                        list.iter().map(|option| format!("mnu_{name} option {}", text(items(option).and_then(|o| o.first())))).collect()
                    };
                    let old: BTreeSet<String> = was.map(|was| options(was)).unwrap_or_default().into_iter().collect();
                    mine.options.extend(options(record).into_iter().filter(|option| !old.contains(option)));
                }
                mine.records.insert(full);
            }
        }
        mine
    }

    /// Whether one of the records on the way is the modder's.
    fn on(&self, world: &Names, path: &[String]) -> Option<String> {
        path.iter().rev().find(|record| world.key(record).is_some_and(|(table, id)| if table == "dialogs" { self.lines.contains(&id) } else { self.records.contains(&full(&table, &id)) })).cloned()
    }
}

fn full(table: &str, id: &str) -> String {
    match table {
        "menus" => format!("mnu_{}", identifier(id)),
        "scripts" => format!("script_{}", identifier(id)),
        "mission_templates" => format!("mt_{}", identifier(id)),
        _ => id.to_owned(),
    }
}

fn talk(line: &Json) -> String {
    // the names of the states are left out: a talk that was given none gets one by its place
    let part = |at: usize| items(line).and_then(|parts| parts.get(at)).map(Json::to_string).unwrap_or_default();
    alike(&format!("{}{}{}", part(2), part(3), part(5)))
}

/// Local variables by the order they come in: a block that is written anew may name them anew.
fn alike(block: &str) -> String {
    let mut seen: Vec<&str> = Vec::new();
    let mut out = String::new();
    let mut parts = block.split("\":");
    out.push_str(parts.next().unwrap_or_default());
    for part in parts {
        let end = part.find('"').unwrap_or(part.len());
        let name = &part[..end];
        // `"list":[` is no variable, nor are words in a text
        if out.ends_with('\\') || name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            out.push_str("\":");
            out.push_str(part);
            continue;
        }
        let at = seen.iter().position(|known| *known == name).unwrap_or_else(|| {
            seen.push(name);
            seen.len() - 1
        });
        out.push_str(&format!("\":{at}{}", &part[end..]));
    }
    out
}

/// How a record of a problem is called and where it is written.
struct Names<'a> {
    atlas: &'a Atlas,
    tables: &'a Tables,
    /// `menus camp option rest` -> `menus/camp.uw: line 40`
    places: HashMap<String, &'a str>,
}

impl<'a> Names<'a> {
    fn new(atlas: &'a Atlas, tables: &'a Tables) -> Self {
        let places = tables.places.iter().map(|place| (format!("{} {}", place.table, place.id), place.said.trim_start_matches(".\\").trim_start_matches("./"))).collect();
        Names { atlas, tables, places }
    }

    /// The table and the name in it a problem's record means. A trigger of the map has none: all it says is its name.
    fn key(&self, record: &str) -> Option<(String, String)> {
        let first = record.split(' ').next()?;
        if let Some(rest) = record.strip_prefix("dialog line ") {
            let at: usize = rest.split(' ').next()?.parse().ok()?;
            return Some(("dialogs".to_owned(), uw_decomp::project::load::talk_key(self.tables.records.get("dialogs")?.get(at)?)));
        }
        if record.starts_with("simple trigger ") || record.starts_with("trigger ") {
            let (table, words) = if record.starts_with("simple") { ("simple_triggers", 3) } else { ("triggers", 2) };
            let at: usize = record.split(' ').nth(words - 1)?.parse().ok()?;
            return Some((table.to_owned(), self.tables.records.get(table)?.get(at)?.to_string()));
        }
        let (table, prefix) = [("menus", "mnu_"), ("scripts", "script_"), ("mission_templates", "mt_")].into_iter().find(|(_, prefix)| first.starts_with(prefix))?;
        Some((table.to_owned(), first[prefix.len()..].to_owned()))
    }

    /// `menus/camp.uw: line 40`
    fn place(&self, record: &str) -> Option<String> {
        let (table, id) = self.key(record)?;
        // a choice may be written elsewhere than its menu: `extend menu Camp`
        let own = record.split_once(" option ").and_then(|(_, option)| self.places.get(&format!("menus {id} option {option}")));
        own.or_else(|| self.places.get(&format!("{table} {id}"))).map(|said| (*said).to_owned())
    }

    /// `menu camp, choice rest`
    fn call(&self, record: &str) -> String {
        let name = |id: &str| self.atlas.game_name(id).map(str::to_owned);
        if let Some((menu, option)) = record.split_once(" option ") {
            return format!("menu {}, choice {option}", name(menu).unwrap_or_else(|| menu.trim_start_matches("mnu_").to_owned()));
        }
        if let Some(menu) = record.strip_prefix("mnu_") {
            return format!("menu {}", name(record).unwrap_or_else(|| menu.to_owned()));
        }
        if let Some(script) = record.strip_prefix("script_") {
            return name(record).unwrap_or_else(|| script.to_owned());
        }
        match record.split_once("(every ").and_then(|(_, rest)| rest.strip_suffix(" h)")) {
            Some("1") => "what happens every hour".to_owned(),
            Some("0") => "what happens all the time".to_owned(),
            Some(hours) => format!("what happens every {hours} hours"),
            None => bare(record),
        }
    }
}

/// A message of the simulator without the kit's names of operations.
fn plainly(message: &str) -> String {
    if message.starts_with("division by zero") {
        return "something is divided by zero".to_owned();
    }
    let Some((op, rest)) = message.strip_prefix('\'').and_then(|rest| rest.split_once('\'')) else { return message.to_owned() };
    let subject = ["store_", "troop_", "party_", "faction_", "quest_", "item_", "scene_", "agent_"].iter().find_map(|subject| op.strip_prefix(subject));
    let mut words = subject.unwrap_or(op).split('_').filter(|word| !word.is_empty());
    let mut said = words.next().unwrap_or_default().to_owned();
    for word in words {
        let mut letters = word.chars();
        said.extend(letters.next().map(|first| first.to_ascii_uppercase()));
        said.push_str(letters.as_str());
    }
    format!("`{said}`{rest}")
}

/// A robot at the first moment of a new game, and what notes which operations ran.
fn start(atlas: Atlas, records: &BTreeMap<String, Vec<Json>>, args: &Wants, mine: &Mine, names: Option<&Names>) -> (Robot, Arc<Watch>) {
    let (mut world, mut vm) = load(atlas, records, args.seed, false);
    // a `.play` file calls the mod's own variables by name
    world.vars = names.map(|names| names.tables.vars.clone()).unwrap_or_default();
    let counts = records.iter().map(|(table, list)| (table.clone(), list.len())).collect();
    let watch = Arc::new(Watch::new(world.atlas.ops.iter().map(|op| (op.name.as_str(), op.signature.as_str())), &counts));
    if let Some(host) = vm.host.as_mut() {
        host.watch = Some(Arc::clone(&watch));
        // what the tables themselves say is `uw check`'s
        host.problems.clear();
    }
    let mut play = Play::new(world, vm);
    play.quiet = true;
    play.log = Some(Log::default());
    play.patience = 2;
    play.keep_drawn(Some(&mine.records));
    let mut robot = Robot { play, steps: Vec::new(), walk: Walk::default(), taken: HashMap::new(), ways: BTreeMap::new(), open: BTreeSet::new(), first: BTreeMap::new(), depth: 0, most: args.steps, until_doors: true, begun: args.begun, limit: Duration::from_secs(args.seconds as u64), word: names.map(|_| Instant::now()) };
    robot.play.listen();
    robot.play.call("game_start", &[]);
    robot.play.follow(None, false, 0);
    robot.look();
    (robot, watch)
}

/// What the robot found in a record of the game that the mod only adds to may be the game's own, met on a way it did
/// not take without the mod. The same steps are gone in the game as it was: these are found there too.
fn the_games_own(atlas: &Atlas, records: &BTreeMap<String, Vec<Json>>, args: &Wants, finds: &[(String, Find)]) -> Vec<String> {
    let (mut robot, _) = start(atlas.clone(), records, args, &Mine::default(), None);
    let (new_game, known) = (robot.play.now.clone(), robot.walk.finds.clone());
    let mut out = Vec::new();
    for (name, find) in finds {
        robot.play.now = new_game.clone();
        robot.walk.finds.clone_from(&known);
        for step in &find.steps {
            // a choice is found by its words: the mod's own may stand before it
            let command = match step.split_once("   # ") {
                None => step.clone(),
                Some((_, said)) => match robot.choices().into_iter().find(|(_, command)| command.split_once("   # ").is_some_and(|(_, other)| other == said)) {
                    Some((_, command)) => command,
                    None => break,
                },
            };
            robot.act(&command);
        }
        if robot.walk.finds.contains_key(name) {
            out.push(name.clone());
        }
    }
    out
}

/// Walks through the whole module: once with a full purse, once with an empty one.
fn walk(atlas: Atlas, records: &BTreeMap<String, Vec<Json>>, args: &Wants, mine: &Mine, names: Option<&Names>) -> Walk {
    let (mut robot, watch) = start(atlas, records, args, mine, names);
    let new_game = robot.play.now.clone();
    // a day later the lords have set out and the towns have their goods
    robot.home();
    robot.act("wait 1 days");
    robot.home();
    let (settled, way) = (robot.play.now.clone(), robot.steps.clone());

    for depth in DEPTHS {
        robot.depth = depth;
        robot.taken.clear();
        robot.ways.clear();
        robot.open.clear();
        // the first menu is the one a new game begins with
        if robot.play.world.ids.contains_key("mnu_start_game_0") {
            robot.steps.clear();
            robot.play.now = new_game.clone();
            let first = format!("menu {}", robot.play.world.typed("mnu_start_game_0"));
            robot.act(&first);
            robot.explore(0);
        }
        for gold in [RICH, 0] {
            robot.play.now = settled.clone();
            robot.steps.clone_from(&way);
            robot.act(&format!("set gold {gold}"));
            let (settled, way) = (robot.play.now.clone(), robot.steps.clone());
            for command in robot.beginnings(mine) {
                if robot.walk.steps >= robot.most {
                    break;
                }
                robot.act(&command);
                robot.explore(0);
                robot.steps.clone_from(&way);
                robot.play.now = settled.clone();
            }
            // with an empty purse the same choices are made once more
            robot.taken.clear();
        }
        if robot.open.is_empty() || robot.walk.cut || robot.late(EXPLORED) {
            break;
        }
    }
    robot.traps();
    robot.until_doors = false;
    robot.doors(&settled, &way);
    if names.is_some() {
        let dialogs = records.get("dialogs").map(Vec::as_slice).unwrap_or_default();
        let lines = (0..dialogs.len()).filter(|at| mine.lines.contains(&uw_decomp::project::load::talk_key(&dialogs[*at]))).collect();
        let scripts: Vec<String> = scripts(&args.dir).iter().filter_map(|file| std::fs::read_to_string(file).ok()).collect();
        robot.lives(mine, &lines, args.seed.unsigned_abs(), &settled, &way, &scripts, &new_game);
    }
    robot.play.now = settled.clone();
    robot.days(args.days);

    let log = robot.play.log.take().unwrap_or_default();
    let steps = robot.walk.steps;
    if let Some(names) = names {
        let own: Vec<(String, Find)> = robot.walk.finds.iter().filter(|(_, find)| mine.on(names, &find.path).is_some()).map(|(name, find)| (name.clone(), find.clone())).collect();
        for (name, find) in own.into_iter().take(40) {
            // a long way to a problem is still a way
            if robot.late(85) {
                break;
            }
            let way = robot.shorten(&find, &name, &settled, &way);
            if let Some(find) = robot.walk.finds.get_mut(&name) {
                find.steps = way;
            }
        }
    }
    robot.walk.steps = steps;
    let lines = records.get("dialogs").map(Vec::as_slice).unwrap_or_default();
    let mut walk = robot.walk;
    walk.said = log.said.iter().filter_map(|at| lines.get(*at)).map(uw_decomp::project::load::talk_key).collect();
    walk.picked = log.picked;
    walk.ran = watch.ran();
    walk.ran.extend(log.records.keys().cloned());
    walk.ran.extend(robot.first.keys().map(|id| robot.play.world.menus[*id].name.clone()));
    walk.heavy = log.records.into_iter().map(|(record, steps)| (bare(&record), steps)).collect();
    walk
}

struct Wants {
    dir: PathBuf,
    days: i64,
    steps: usize,
    seconds: usize,
    /// The time counts from here.
    begun: Instant,
    seed: i64,
    all: bool,
    atlas: Option<PathBuf>,
}

fn parse(args: &[String]) -> Result<Wants, String> {
    let mut wants = Wants { dir: PathBuf::from("."), days: 30, steps: 20_000, seconds: SECONDS, begun: Instant::now(), seed: 1, all: false, atlas: None };
    let mut folder = false;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = || it.next().cloned().ok_or_else(|| format!("{arg} needs a value\n{USAGE}"));
        let number = |value: String| value.parse::<u32>().map_err(|_| format!("{arg} needs a number\n{USAGE}"));
        match arg.as_str() {
            "--days" => wants.days = number(value()?)?.into(),
            "--steps" => wants.steps = number(value()?)? as usize,
            "--seconds" => wants.seconds = (number(value()?)? as usize).max(1),
            "--seed" => wants.seed = number(value()?)?.into(),
            "--all" => wants.all = true,
            "--atlas" => wants.atlas = Some(value()?.into()),
            other if !other.starts_with('-') && !folder => {
                wants.dir = other.into();
                folder = true;
            }
            other => return Err(format!("unknown argument `{other}`\n{USAGE}")),
        }
    }
    Ok(wants)
}

/// The records of what the project stands on.
pub(super) fn game(atlas: &Atlas) -> BTreeMap<String, Vec<Json>> {
    atlas.tables.iter().map(|(name, table)| (name.clone(), table.entries.iter().map(|entry| entry.value.clone()).collect())).collect()
}

/// `uw test [folder]`.
pub fn cmd(args: &[String]) -> ExitCode {
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let mut wants = match parse(args) {
        Ok(wants) => wants,
        Err(message) => return crate::fail(&message),
    };
    let (atlas, tables) = match project(&wants.dir, wants.atlas.clone()) {
        Ok(found) => found,
        Err(message) => return crate::fail(&message),
    };
    let failed = own_tests(&atlas, &tables, &wants);
    let mine = Mine::of(&atlas, &tables.records);
    if mine.records.is_empty() && mine.lines.is_empty() && !wants.all {
        println!("Nothing is changed yet: this is the game as it was. Change something, then test again.");
        return if failed == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE };
    }
    println!("A robot plays your mod, and the game without it, to tell the two apart...");
    let begun = Instant::now();
    wants.begun = begun;
    let game = game(&atlas);
    let nothing = Mine::default();
    let names = Names::new(&atlas, &tables);
    let (with, without) = std::thread::scope(|scope| {
        let without = scope.spawn(|| uw_sim::with_big_stack(|| the_game(&atlas, &game, &wants, &nothing)));
        let with = uw_sim::with_big_stack(|| walk(atlas.clone(), &tables.records, &wants, &mine, Some(&names)));
        (with, without.join())
    });
    let Ok(mut without) = without else { return crate::fail("the walk through the game without the mod broke off") };
    let doubted: Vec<(String, Find)> = with
        .finds
        .iter()
        .filter(|(name, find)| find.end == End::Found && !without.finds.contains_key(*name) && !find.steps.is_empty() && mine.on(&names, &find.path).is_some())
        .take(40)
        .map(|(name, find)| (name.clone(), find.clone()))
        .collect();
    if !doubted.is_empty() {
        for name in uw_sim::with_big_stack(|| the_games_own(&atlas, &game, &wants, &doubted)) {
            if let Some(find) = with.finds.get(&name) {
                without.finds.insert(name, find.clone());
            }
        }
    }
    let found = report(&names, &mine, &with, &without, &wants);
    println!("\n{} choices in {} menus, {} lines of talk, {} days, {:.0} s.", with.picked.len(), with.picked.iter().filter_map(|option| option.split(' ').next()).collect::<BTreeSet<_>>().len(), with.said.len(), with.days, begun.elapsed().as_secs_f64());
    if !with.late.is_empty() {
        println!("Not reached in {} s: {}. --seconds {} gives the robot more time.", wants.seconds, with.late.join("; "), wants.seconds * 4);
    } else if with.cut {
        println!("There was more to see: --steps {} lets the robot go on.", wants.steps * 4);
    }
    println!("Not tried: 3D scenes (the robot only wins, loses and leaves them; a .play file can fight one through), how a screen looks, what is heard.");
    println!("Parties rode, chased and fought by a rough model, not as the game does it.");
    if found + failed == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// The walk through the game without the mod: the same every time, so it is kept.
fn the_game(atlas: &Atlas, records: &BTreeMap<String, Vec<Json>>, wants: &Wants, nothing: &Mine) -> Walk {
    let kept = wants.dir.join("target").join("uw-play").join("game.json");
    let program = std::env::current_exe().and_then(std::fs::metadata).and_then(|about| about.modified()).ok();
    let mut mark = std::hash::DefaultHasher::new();
    std::hash::Hash::hash(&serde_json::to_string(records).unwrap_or_default(), &mut mark);
    let stamp = format!("{:x} {} {} {} {program:?}", std::hash::Hasher::finish(&mark), wants.days, wants.steps, wants.seed);
    if let Ok(text) = std::fs::read_to_string(&kept)
        && let Some((first, rest)) = text.split_once('\n')
        && first == stamp
        && let Ok(walk) = serde_json::from_str(rest)
    {
        return walk;
    }
    let walk = walk(atlas.clone(), records, wants, nothing, None);
    // half a walk is not kept: another time there may be time for all of it
    if !walk.late.is_empty() {
        return walk;
    }
    // only a speed-up: a folder that cannot be written to is no reason to stop
    if let (Some(folder), Ok(text)) = (kept.parent(), serde_json::to_string(&walk)) {
        let _ = std::fs::create_dir_all(folder).and_then(|()| std::fs::write(&kept, format!("{stamp}\n{text}")));
    }
    walk
}

/// Runs the project's `*.play` files, each in a new game. How many did not hold.
fn own_tests(atlas: &Atlas, tables: &Tables, wants: &Wants) -> usize {
    let files = scripts(&wants.dir);
    let mut failed = 0;
    let records = if files.is_empty() { BTreeSet::new() } else { Mine::of(atlas, &tables.records).records };
    for file in files {
        let name = file.strip_prefix(&wants.dir).unwrap_or(&file).display().to_string();
        let script = match std::fs::read_to_string(&file) {
            Ok(script) => script,
            Err(error) => {
                println!("FAILED  {name}: {error}");
                failed += 1;
                continue;
            }
        };
        let (wrong, missed, rough) = uw_sim::with_big_stack(|| {
            let (mut world, vm) = load(atlas.clone(), &tables.records, wants.seed, false);
            world.vars.clone_from(&tables.vars);
            let theirs = Theirs { records: records.clone(), old: BTreeSet::new(), missed: BTreeSet::new() };
            let mut play = begin_for(Some(theirs), world, vm, true);
            // the beginning of a game is the robot's to look at
            play.now.vm.host.iter_mut().for_each(|host| {
                host.unmodelled.clear();
                host.recorded.clear();
                host.rough.clear();
            });
            let mut wrong = None;
            for (number, line) in script.lines().enumerate() {
                match play.command(line) {
                    Ok(true) => {}
                    Ok(false) => break,
                    Err(message) => {
                        wrong = Some(format!("line {}: {message}", number + 1));
                        break;
                    }
                }
            }
            let rough: Vec<String> = play.now.vm.host.iter().flat_map(|host| &host.rough).filter(|(_, ways)| ways.iter().flatten().any(|record| records.contains(record))).map(|(op, _)| plainly(&format!("'{op}'"))).collect();
            let missed = play.now.vm.host.map(|host| host.unmodelled.into_iter().chain(host.recorded).filter(|(_, ways)| ways.iter().flatten().any(|record| records.contains(record))).map(|(op, _)| plainly(&format!("'{op}'"))).collect::<Vec<_>>());
            (wrong, missed.unwrap_or_default(), rough)
        });
        match wrong {
            None if missed.is_empty() => println!("ok      {name}"),
            None => println!("ok      {name}, but not verified, for it has no effect here: {}", missed.join(", ")),
            Some(message) => {
                println!("FAILED  {name}: {message}");
                failed += 1;
            }
        }
        if !rough.is_empty() {
            println!("        by a rough model only, so the game may do it otherwise: {}", few(&rough.iter().map(String::as_str).collect::<Vec<_>>()));
        }
    }
    failed
}

/// The `*.play` files of a project, in order.
fn scripts(dir: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                if entry.file_name() != "target" {
                    walk(&path, found);
                }
            } else if path.extension().is_some_and(|ending| ending == "play") {
                found.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(dir, &mut files);
    files.sort();
    files
}

/// What ran in the modder's records and has no effect in the simulator, which says nothing about the mod: neither
/// right nor wrong. The operation, and the records.
fn not_verified<'w>(names: &Names, mine: &Mine, with: &'w Ways, without: &Ways) -> BTreeMap<&'w str, BTreeSet<String>> {
    let mut missed: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for (op, ways) in with {
        let known = without.get(op);
        for way in ways.iter().filter(|way| !known.is_some_and(|known| known.contains(*way))) {
            if let Some(record) = mine.on(names, way) {
                missed.entry(op).or_default().insert(names.call(&record));
            }
        }
    }
    missed
}

/// Says what was found. How many of them are in what the modder wrote.
fn report(names: &Names, mine: &Mine, with: &Walk, without: &Walk, wants: &Wants) -> usize {
    // an operation the game itself gives such a thing can take it
    let used: BTreeSet<&str> = without.finds.values().map(|find| find.message.as_str()).filter(|message| message.contains(" is given ")).collect();
    let new = with.finds.iter().filter(|(key, find)| !without.finds.contains_key(*key) && !used.contains(find.message.as_str()));
    let (mut own, mut others) = (Vec::new(), Vec::new());
    for (_, find) in new {
        match mine.on(names, &find.path) {
            Some(record) => own.push((record, find)),
            None => others.push((find.path.last().cloned().unwrap_or_default(), find)),
        }
    }
    // the shortest way first; the same words about the same record once
    let say = |list: &mut Vec<(String, &Find)>| {
        list.sort_by_key(|(record, find)| (find.steps.len(), record.clone()));
        let mut said = BTreeSet::new();
        list.retain(|(record, find)| said.insert((bare(record), find.message.clone())));
        for (record, find) in list {
            println!("\n  {}", names.place(record).unwrap_or_else(|| names.call(record)));
            println!("    {}: {}", names.call(record), plainly(&find.message));
            if let Some(at) = find.path.iter().rposition(|step| step == record).filter(|at| at + 1 < find.path.len()) {
                println!("    it happens in {}", find.path[at + 1..].iter().map(|step| names.call(step)).collect::<Vec<_>>().join(", in "));
            }
            println!("    to see it, in `uw play`:");
            for step in &find.steps {
                println!("      {step}");
            }
        }
    };
    say(&mut own);
    let missed = not_verified(names, mine, &with.missed, &without.missed);
    let rough = not_verified(names, mine, &with.rough, &without.rough);
    if !rough.is_empty() {
        let ops: Vec<String> = rough.keys().map(|op| plainly(&format!("'{op}'"))).collect();
        println!("\nBy a rough model only, so the game may do it otherwise: {}", few(&ops.iter().map(String::as_str).collect::<Vec<_>>()));
    }
    match own.len() {
        0 if missed.is_empty() && !with.cut => println!("\nThe robot found nothing wrong in what you wrote."),
        0 => println!("\nThe robot found nothing wrong in the part of it that it could try."),
        1 => println!("\n1 problem in what you wrote (above)."),
        n => println!("\n{n} problems in what you wrote (above)."),
    }
    if !others.is_empty() {
        if wants.all {
            println!("\nIn records you did not touch, and not met in the game without your mod:");
            say(&mut others);
        } else {
            println!("{} more in records you did not touch, which the game without your mod did not show: `uw test --all` lists them.", others.len());
        }
    }

    if !missed.is_empty() {
        println!("\nNot verified: these have no effect here, so what follows from them is only seen in the game:");
        for (op, records) in &missed {
            println!("  {}, in {}", plainly(&format!("'{op}'")), records.iter().map(String::as_str).collect::<Vec<_>>().join(", "));
        }
    }
    let tried = |all: usize, left: usize, what: &str| (all > 0).then(|| format!("{} of {all} {what}", all - left));
    let runs = |record: &&String| record.starts_with("mnu_") || record.starts_with("script_");
    let parts: Vec<String> = [
        tried(mine.options.len(), mine.options.iter().filter(|option| !with.picked.contains(*option)).count(), "options"),
        tried(mine.lines.len(), mine.lines.iter().filter(|line| !with.said.contains(*line)).count(), "lines of talk"),
        tried(mine.records.iter().filter(runs).count(), mine.records.iter().filter(runs).filter(|record| !with.ran.contains(*record)).count(), "menus and procedures"),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !parts.is_empty() {
        println!("Of what you wrote or changed it reached {}.", parts.join(", "));
    }

    let (mut before, mut now) = (without.heavy.iter().collect::<Vec<_>>(), with.heavy.iter().collect::<Vec<_>>());
    before.sort_by_key(|(_, steps)| std::cmp::Reverse(**steps));
    now.sort_by_key(|(_, steps)| std::cmp::Reverse(**steps));
    if let Some((record, most)) = before.first() {
        for (slow, steps) in now.iter().filter(|(_, steps)| **steps > **most * 3 / 2).take(5) {
            println!("Slow: {} runs {steps} operations in one go; the game's own longest, {}, runs {most}.", names.call(slow), names.call(record));
        }
    }
    if with.parties.1 > without.parties.1 * 3 / 2 + 20 {
        println!("The map fills up: {} parties after {} days, {} without your mod.", with.parties.1, with.days, without.parties.1);
    }

    let mut unseen: Vec<String> = Vec::new();
    unseen.extend(mine.options.iter().filter(|option| !with.picked.contains(*option)).map(|option| names.call(option)));
    unseen.extend(mine.lines.iter().filter(|line| !with.said.contains(*line)).map(|line| {
        let mut parts = line.splitn(3, '|');
        let (state, _, words) = (parts.next(), parts.next(), parts.next().unwrap_or_default());
        format!("talk at {}: \"{}\"", state.unwrap_or_default(), words.chars().take(60).collect::<String>())
    }));
    unseen.extend(mine.records.iter().filter(|record| with.doors.contains(*record)).map(|record| format!("{} (opened by its name all the same)", names.call(record))));
    unseen.extend(mine.records.iter().filter(|record| (record.starts_with("mnu_") || record.starts_with("script_")) && !with.ran.contains(*record)).map(|record| names.call(record)));
    if !unseen.is_empty() {
        println!("\nYours, but the robot never got there (nothing leads to it, or its condition never held):");
        let most = if wants.all { usize::MAX } else { 25 };
        for what in unseen.iter().take(most) {
            println!("  {what}");
        }
        if unseen.len() > most {
            println!("  and {} more: `uw test --all` lists them", unseen.len() - most);
        }
    }
    own.len()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn wants() -> Wants {
        Wants { dir: PathBuf::from("."), days: 1, steps: 150, seconds: 600, begun: Instant::now(), seed: 1, all: false, atlas: None }
    }

    #[test]
    fn the_robot_finds_what_was_broken_and_the_way_there() {
        let (atlas, mut records) = crate::play::tests::module();
        let before = walk(atlas.clone(), &records, &wants(), &Mine::default(), None);
        let menus = records.get_mut("menus").unwrap();
        let options = menus[0][5].as_array_mut().unwrap();
        options.insert(0, json!(["beg", [], "Beg", [[1528, "trp_player", 10], [1726, "trp_player"]]]));
        options.insert(1, json!(["split", [], "Split", [[2123, "$x", 5, 0]]]));
        options.insert(2, json!(["fall", [], "Fall", [[2060, "mnu_pit"]]]));
        options.insert(3, json!(["wish", [[30, 1, 2]], "Wish", []]));
        menus.push(json!(["pit", 0, "A pit.", "none", [], [["shout", [], "Shout", [[2060, "mnu_pit"]]]]]));
        menus.push(json!(["wall", 0, "A wall.", "none", [], []]));

        let tables = Tables { records, places: vec![Place { table: "menus".to_owned(), id: "hut option split".to_owned(), said: "own.uw: line 7".to_owned() }], vars: Vec::new() };
        // what the project stands on is the atlas
        let mut native = atlas;
        for (name, table) in &mut native.tables {
            let old = crate::play::tests::module().1.remove(name).unwrap_or_default();
            table.entries = old.into_iter().enumerate().map(|(index, value)| serde_json::from_value(json!({ "index": index, "name": value[0].as_str(), "id": null, "dup": null, "line": null, "value": value })).unwrap()).collect();
        }
        let names = Names::new(&native, &tables);
        let mine = Mine::of(&native, &tables.records);
        assert!(mine.options.contains("mnu_hut option beg") && !mine.options.contains("mnu_hut option nap"), "{mine:?}");
        assert!(mine.records.contains("mnu_pit") && !mine.records.contains("script_loop"), "{mine:?}");

        let after = walk(native.clone(), &tables.records, &wants(), &mine, Some(&names));
        let found = |record: &str, words: &str| after.finds.values().find(|find| find.path.last().is_some_and(|last| last == record) && find.message.contains(words)).unwrap_or_else(|| panic!("{record}: {words}: {:#?}", after.finds));
        assert_eq!(found("mnu_hut option beg", "gives 10 gold").steps.last().unwrap(), "1   # Beg");
        assert_eq!(found("mnu_pit", "no way out").steps[1..], ["go main_hut_", "3   # Fall"].map(|step| step.replace("main_hut_", "hut")));
        assert_eq!(names.place(found("mnu_hut option split", "division by zero").path.last().unwrap()).unwrap(), "own.uw: line 7");
        found("mnu_wall", "no choice can be made");
        assert!(after.doors.contains("mnu_wall") && !after.picked.contains("mnu_hut option wish"));
        // the game's own faults are known by the walk without the mod
        assert!(before.finds.keys().all(|key| after.finds.contains_key(key)), "{:#?}", before.finds);
        // an operation that only writes itself down is no fault, and is not passed over in silence either
        assert_eq!(not_verified(&names, &mine, &after.missed, &before.missed).into_iter().map(|(op, records)| (op, records.len())).collect::<Vec<_>>(), [("troop_equip_items", 1)]);
        assert_eq!(report(&names, &mine, &after, &before, &wants()), 4);
        assert_eq!(report(&names, &Mine::default(), &before, &before, &wants()), 0);
    }

    #[test]
    fn a_line_with_other_names_for_its_variables_is_the_same_line() {
        let line = |a: &str, b: &str| talk(&json!([1, "state", [[1, a], [2, a, b]], "Words: \":x", "next", [[3, b]]]));
        assert_eq!(line(":x", ":y"), line(":uw_t1", ":x"));
        assert_ne!(line(":x", ":y"), line(":x", ":x"));
        assert_ne!(line(":x", "$y"), line(":x", ":y"));
    }

    #[test]
    fn messages_say_no_names_of_the_kit() {
        assert_eq!(plainly("'party_add_members' is given no party at all (-1)"), "`addMembers` is given no party at all (-1)");
        assert_eq!(plainly("division by zero in 'store_div'"), "something is divided by zero");
        assert_eq!(bare("dialog line 12 (start -> ask)"), "talk (start -> ask)");
    }
}
