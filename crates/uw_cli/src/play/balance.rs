//! `uw balance`: whether what a mod adds is as strong, and costs as much, as its like in the game.
//!
//! Nothing here says what is right: the game itself is the measure. Every troop is weighed by the same rough sum
//! (what it deals, what it can take), and a new troop is set beside the game's troops of the same wage. How far the
//! game's own troops stand from each other tells what still counts as normal. The same goes for an item and its price.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::process::ExitCode;

use serde_json::Value as Json;
use uw_sim::{ItemStats, Vm, TROOP_EQUIPMENT_SLOTS};

use super::robot::Mine;
use super::{begin, load, project, text, Play};

const USAGE: &str = "usage: uw balance [folder] [--days <n>] [--all] [--atlas <atlas.json>]";

/// How many of the game's nearest in wage or price stand beside a new one.
const BESIDE: usize = 8;

/// `tf_mounted`, `tf_guarantee_*` (header_troops.py).
const HERO: i64 = 0x10;
const SURE_ARMOR: i64 = 0x0020_0000;
const SURE_BOOTS: i64 = 0x0010_0000;
const SURE_HELMET: i64 = 0x0040_0000;
const SURE_GLOVES: i64 = 0x0080_0000;
const SURE_HORSE: i64 = 0x0100_0000;
const SURE_SHIELD: i64 = 0x0200_0000;
const SURE_RANGED: i64 = 0x0400_0000;
/// `itp_merchandise` (header_items.py): shops sell it.
const SOLD: i64 = 0x1_0000;

/// `itp_type_*` (header_items.py).
const HORSE: i64 = 1;
const ONE_HANDED: i64 = 2;
const POLEARM: i64 = 4;
const SHIELD: i64 = 7;
const HEAD: i64 = 12;
const BODY: i64 = 13;
const FOOT: i64 = 14;
const HAND: i64 = 15;

/// What a blow of this strength and kind (cut, pierce, blunt) does through armour: the factors are those of the
/// game's `module.ini`, taken over armour as light, middling and heavy troops wear it.
fn through(raw: f64, kind: i64) -> f64 {
    let (soak, less) = match kind {
        1 => (0.65, 0.5),
        2 => (0.5, 0.75),
        _ => (0.8, 1.0),
    };
    let one = |armor: f64| (raw - armor * soak * 0.75).max(0.0) * (-less * armor * 0.75 * 0.014).exp();
    (one(8.0) + one(25.0) + one(45.0)) / 3.0
}

/// What a weapon does in a swing's time, in a hand of this strength.
fn blows(stats: &ItemStats, extra: f64, factor: f64) -> f64 {
    let blow = |raw: i64, kind: i64| if raw > 0 { through((raw as f64 + extra) * factor, kind) } else { 0.0 };
    let best = blow(stats.swing_damage, stats.swing_damage_type).max(blow(stats.thrust_damage, stats.thrust_damage_type) * 0.8);
    best * stats.speed_rating as f64 / 100.0 * (1.0 + (stats.weapon_length as f64 - 100.0) / 500.0)
}

fn shots(stats: &ItemStats, extra: f64, factor: f64) -> f64 {
    through((stats.thrust_damage as f64 + extra) * factor, stats.thrust_damage_type.max(1)) * stats.speed_rating as f64 / 100.0
}

fn melee(kind: i64) -> bool {
    (ONE_HANDED..=POLEARM).contains(&kind)
}

fn ranged(kind: i64) -> bool {
    matches!(kind, 8..=10 | 16 | 17)
}

/// How much armour a horse, a shield or clothing is, how strong a weapon: only to be set beside its own kind.
fn worth(kind: i64, stats: &ItemStats) -> Option<f64> {
    let n = |value: i64| value as f64;
    let worth = match kind {
        HORSE => n(stats.hit_points) / 100.0 * (1.0 + n(stats.body_armor) / 40.0) * n(stats.shoot_speed) / 40.0 * (1.0 + n(stats.speed_rating) / 100.0) * (1.0 + n(stats.thrust_damage) / 60.0),
        SHIELD => n(stats.hit_points) * (1.0 + n(stats.body_armor) / 20.0) * (1.0 + n(stats.weapon_length) / 100.0),
        HEAD..=HAND => n(stats.head_armor + stats.body_armor + stats.leg_armor),
        kind if melee(kind) => blows(stats, 3.0, 1.1),
        kind if ranged(kind) => shots(stats, 20.0, 1.1) * (1.0 + n(stats.shoot_speed) / 100.0),
        _ => return None,
    };
    (worth > 0.0).then_some(worth)
}

#[derive(Debug, Clone)]
struct Troop {
    id: String,
    name: String,
    level: i64,
    wage: i64,
    power: f64,
    hero: bool,
    /// It is met in the campaign: in a party's troops, or on the way of one to another. The game also holds troops
    /// for multiplayer only, whose level says nothing of their strength.
    met: bool,
    /// The troops it can become.
    next: Vec<String>,
}

#[derive(Debug, Clone)]
struct Item {
    id: String,
    name: String,
    kind: i64,
    price: i64,
    worth: f64,
    sold: bool,
}

/// The troops and items of a module at the start of a new game.
struct Module {
    play: Play,
    troops: Vec<Troop>,
    items: Vec<Item>,
}

/// How strong a troop is: the root of what it deals times what it can take, so that two of a kind are twice one.
fn power(vm: &Vm, ids: &BTreeMap<String, i64>, troop: i64) -> Option<f64> {
    let state = vm.troop_states.get(&troop)?;
    let skill = |name: &str| ids.get(&format!("skl_{name}")).and_then(|id| state.skills.get(id)).copied().unwrap_or(0) as f64;
    let strength = state.attributes.get(&0).copied().unwrap_or(0) as f64;
    let mastery = |kind: i64| {
        let which = match kind {
            2 => 0,
            3 => 1,
            4 => 2,
            8 => 3,
            9 => 4,
            10 => 5,
            _ => 6,
        };
        0.85 + state.proficiencies.get(&which).copied().unwrap_or(0) as f64 * 0.0015
    };
    let worn: Vec<(i64, &ItemStats)> = state
        .inventory
        .range(TROOP_EQUIPMENT_SLOTS..)
        .filter_map(|(_, slot)| Some((*vm.item_types.get(&slot.item)?, vm.item_stats.get(&slot.item)?)))
        .collect();
    // of several of a kind the troop carries one, any of them
    let mean = |pick: &dyn Fn(i64) -> bool, value: &dyn Fn(i64, &ItemStats) -> f64| {
        let all: Vec<f64> = worn.iter().filter(|(kind, _)| pick(*kind)).map(|(kind, stats)| value(*kind, stats)).collect();
        if all.is_empty() { 0.0 } else { all.iter().sum::<f64>() / all.len() as f64 }
    };
    // what is not sure to be worn is worn about every other time
    let sure = |flag: i64| if state.flags & flag != 0 { 1.0 } else { 0.5 };

    let hand = mean(&melee, &|kind, stats| blows(stats, strength / 5.0, (1.0 + 0.08 * skill("power_strike")) * mastery(kind)));
    let shooting = mean(&ranged, &|kind, stats| {
        // a bow's strength is mostly its owner's, a crossbow's its own
        let (extra, skill) = match kind {
            8 => (8.0, 0.14 * skill("power_draw")),
            10 => (0.0, 0.10 * skill("power_throw")),
            _ => (0.0, 0.0),
        };
        shots(stats, extra, (1.0 + skill) * mastery(kind))
    });
    let horse = mean(&|kind| kind == HORSE, &|_, stats| 1.0 + stats.hit_points as f64 * (1.0 + stats.body_armor as f64 / 50.0) / 400.0) * sure(SURE_HORSE);
    let deals = hand.max(2.0) * (1.0 + 0.3 * horse.min(1.0)) + shooting * 0.6 * sure(SURE_RANGED);

    let part = |kind: i64, flag: i64| mean(&|k| k == kind, &|_, stats| (stats.head_armor * 25 + stats.body_armor * 55 + stats.leg_armor * 20) as f64 / 100.0) * sure(flag);
    let armor = part(HEAD, SURE_HELMET) + part(BODY, SURE_ARMOR) + part(FOOT, SURE_BOOTS) + part(HAND, SURE_GLOVES);
    let shield = mean(&|kind| kind == SHIELD, &|_, stats| (stats.hit_points as f64 / 300.0).min(1.5)) * sure(SURE_SHIELD) * (0.4 + 0.04 * skill("shield"));
    let health = 35.0 + strength + 2.0 * skill("ironflesh");
    // a middling blow, bare against dressed
    let bare = 32.0;
    let dressed = (bare - armor * 0.5).max(3.0) * (-armor * 0.0105).exp();
    let takes = health * bare / dressed * (1.0 + shield) * (1.0 + 0.5 * horse);
    (hand + shooting > 0.0).then(|| (deals * takes).sqrt())
}

fn module(atlas: uw_atlas::Atlas, records: &BTreeMap<String, Vec<Json>>) -> Module {
    let (world, vm) = load(atlas, records, 1, false);
    let mut play = begin(world, vm, true);
    let begun = play.now.clone();
    let world = std::rc::Rc::clone(&play.world);
    let none = Vec::new();
    let names = |table: &str| world.names.get(table).unwrap_or(&none);
    let full = |to: &Json| match to {
        Json::Number(n) => n.as_u64().and_then(|n| names("troops").get(n as usize)).cloned().unwrap_or_default(),
        other => format!("trp_{}", text(Some(other)).trim_start_matches("trp_")),
    };
    let templates = records.get("party_templates").into_iter().flatten().filter_map(|record| super::items(super::items(record)?.get(6)?));
    let mut met: BTreeSet<String> = templates.flatten().filter_map(|stack| Some(full(super::items(stack)?.first()?))).collect();
    let mut troops: Vec<Troop> = Vec::new();
    for (at, id) in names("troops").iter().enumerate() {
        let Some(power) = power(&play.now.vm, &world.ids, at as i64) else { continue };
        let level = play.now.vm.troop_levels.get(&(at as i64)).copied().unwrap_or(0);
        // the mod's own rule for wages is asked
        play.call("game_get_troop_wage", &[at as i64, 0]);
        let wage = play.now.vm.trigger_result;
        play.now = begun.clone();
        let record = records.get("troops").and_then(|list| list.get(at)).and_then(super::items);
        let next = [14, 15].into_iter().filter_map(|n| record?.get(n)).map(&full);
        let next: Vec<String> = next.filter(|to| world.ids.get(to).is_some_and(|to| *to > 0)).collect();
        if !next.is_empty() {
            met.insert(id.clone());
            met.extend(next.iter().cloned());
        }
        let hero = play.now.vm.troop_states.get(&(at as i64)).is_some_and(|state| state.flags & HERO != 0);
        let vm = &play.now.vm;
        troops.push(Troop { id: id.clone(), name: vm.troop_names.get(&(at as i64)).cloned().unwrap_or_default(), level, wage, power, hero, met: false, next });
    }
    for troop in &mut troops {
        troop.met = met.contains(&troop.id);
    }
    let vm = &play.now.vm;
    let items = names("items").iter().enumerate().filter_map(|(at, id)| {
        let at = at as i64;
        let kind = *vm.item_types.get(&at)?;
        let price = *vm.item_values.get(&at)?;
        let worth = worth(kind, vm.item_stats.get(&at)?)?;
        Some(Item { id: id.clone(), name: vm.item_names.get(&at).cloned().unwrap_or_default(), kind, price, worth, sold: vm.item_flags.get(&at)? & SOLD != 0 })
    });
    let items = items.collect();
    Module { play, troops, items }
}

/// Things with a measure of what they cost and one of what they give.
struct Measure<'a> {
    /// `(cost, gives, id, name)`, all of the game.
    known: Vec<(f64, f64, &'a str, &'a str)>,
    /// What the game's own come to beside each other: eight of ten lie between these.
    normal: (f64, f64),
}

impl<'a> Measure<'a> {
    fn new(known: Vec<(f64, f64, &'a str, &'a str)>) -> Self {
        let mut measure = Measure { known, normal: (0.0, f64::INFINITY) };
        let mut apart: Vec<f64> = measure.known.iter().filter_map(|(cost, gives, id, _)| Some(gives / measure.beside(*cost, id)?.0)).collect();
        apart.sort_by(f64::total_cmp);
        if apart.len() >= BESIDE {
            let at = |part: f64| apart[((apart.len() - 1) as f64 * part).round() as usize];
            measure.normal = (at(0.1), at(0.9));
        }
        measure
    }

    /// What those of the game that cost about the same give, and one that stands in the middle of them.
    fn beside(&self, cost: f64, but: &str) -> Option<(f64, &'a str)> {
        let mut near: Vec<_> = self.known.iter().filter(|(_, _, id, _)| *id != but).collect();
        if near.len() < BESIDE {
            return None;
        }
        // by the times one is of the other: 10 and 20 are as far apart as 100 and 200
        let far = |other: f64| ((other + 1.0).ln() - (cost + 1.0).ln()).abs();
        near.sort_by(|a, b| far(a.0).total_cmp(&far(b.0)));
        near.truncate(BESIDE);
        near.sort_by(|a, b| a.1.total_cmp(&b.1));
        let middle = near[BESIDE / 2];
        Some((middle.1, middle.3))
    }

    fn verdict(&self, cost: f64, gives: f64, but: &str) -> Option<(f64, &'a str, Verdict)> {
        let (usual, name) = self.beside(cost, but)?;
        let times = gives / usual;
        let verdict = if times > self.normal.1 { Verdict::More } else if times < self.normal.0 { Verdict::Less } else { Verdict::Normal };
        Some((times, name, verdict))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Verdict {
    Less,
    Normal,
    More,
}

/// Lines of the report, and how many of them ask for a second look.
#[derive(Default)]
struct Told {
    lines: Vec<String>,
    odd: usize,
}

impl Told {
    fn say(&mut self, odd: bool, line: String) {
        self.odd += usize::from(odd);
        self.lines.push(format!("  {} {line}", if odd { "!" } else { " " }));
    }
}

fn percent(times: f64) -> String {
    let more = ((times - 1.0) * 100.0).round();
    match more as i64 {
        n if n >= 100 => format!("{times:.1} times as good as"),
        0 => "as good as".to_owned(),
        n if n > 0 => format!("{n}% better than"),
        n => format!("{}% worse than", -n),
    }
}

fn troops(own: &dyn Fn(&str) -> bool, with: &Module, without: &Module) -> Told {
    let mut told = Told::default();
    let soldiers = |module: &Module| -> Vec<Troop> { module.troops.iter().filter(|troop| !troop.hero && troop.wage > 0).cloned().collect() };
    let known = soldiers(without);
    let measure = Measure::new(known.iter().filter(|troop| troop.met).map(|troop| (troop.wage as f64, troop.power, troop.id.as_str(), troop.name.as_str())).collect());
    let before: BTreeMap<&str, &Troop> = without.troops.iter().map(|troop| (troop.id.as_str(), troop)).collect();
    let all: BTreeMap<&str, &Troop> = with.troops.iter().map(|troop| (troop.id.as_str(), troop)).collect();
    for troop in soldiers(with).iter().filter(|troop| own(&troop.id)) {
        let was = before.get(troop.id.as_str());
        let Some((times, like, verdict)) = measure.verdict(troop.wage as f64, troop.power, &troop.id) else { continue };
        let mut line = format!("{}: level {}, wage {}, {} the game's troops of that wage (like {like})", troop.name, troop.level, troop.wage, percent(times));
        if let Some(was) = was.filter(|was| (was.power / troop.power - 1.0).abs() > 0.01) {
            line += &format!("; now {} it was", percent(troop.power / was.power));
        }
        told.say(verdict != Verdict::Normal, line);
        for next in troop.next.iter().filter_map(|next| all.get(next.as_str())).filter(|next| next.power < troop.power * 0.95) {
            told.say(true, format!("{} becomes {}, which is {} it", troop.name, next.name, percent(next.power / troop.power)));
        }
    }
    // a changed item changes everyone who wears it
    let moved = with.troops.iter().filter(|troop| !own(&troop.id)).filter_map(|troop| {
        let times = troop.power / before.get(troop.id.as_str())?.power;
        ((times - 1.0).abs() > 0.05).then(|| format!("{}, which you did not change, is now {} before: it wears something you changed", troop.name, percent(times)))
    });
    for line in moved {
        told.say(false, line);
    }
    told
}

fn items(own: &dyn Fn(&str) -> bool, with: &Module, without: &Module) -> Told {
    let mut told = Told::default();
    let mut measures: BTreeMap<i64, Measure> = BTreeMap::new();
    for item in with.items.iter().filter(|item| own(&item.id)) {
        // what a thing of this worth costs: the price is what is measured
        let measure = measures.entry(item.kind).or_insert_with(|| {
            Measure::new(without.items.iter().filter(|other| other.kind == item.kind && other.sold && other.price > 0).map(|other| (other.worth, other.price as f64, other.id.as_str(), other.name.as_str())).collect())
        });
        let Some((usual, like)) = measure.beside(item.worth, &item.id) else { continue };
        let Some((_, _, verdict)) = measure.verdict(item.worth, item.price as f64, &item.id) else { continue };
        let line = match verdict {
            Verdict::Normal => format!("{}: {} denars, a usual price", item.name, item.price),
            Verdict::Less => format!("{}: {} denars, cheap: as good a thing costs about {usual} in the game (like {like})", item.name, item.price),
            Verdict::More => format!("{}: {} denars, dear: as good a thing costs about {usual} in the game (like {like})", item.name, item.price),
        };
        let best = without.items.iter().filter(|other| other.kind == item.kind && other.sold && other.id != item.id).max_by(|a, b| a.worth.total_cmp(&b.worth));
        match best {
            // beyond the game's best there is nothing to compare a price with
            Some(best) if item.worth > best.worth * 1.15 => {
                told.say(true, format!("{}: {} denars, {} the best of its kind the game sells ({}, {} denars)", item.name, item.price, percent(item.worth / best.worth), best.name, best.price));
            }
            _ => told.say(verdict != Verdict::Normal && (item.sold || item.price > 0), line),
        }
    }
    told
}

/// What `days` in which the player does nothing do to the purse.
fn purse(module: &mut Module, days: i64) -> i64 {
    const FULL: i64 = 10_000;
    module.play.patience = 24;
    let _ = module.play.command(&format!("set gold {FULL}"));
    let _ = module.play.command(&format!("wait {days} days"));
    module.play.now.vm.troop_gold.get(&0).copied().unwrap_or(0) - FULL
}

struct Wants {
    dir: PathBuf,
    days: i64,
    all: bool,
    atlas: Option<PathBuf>,
}

fn parse(args: &[String]) -> Result<Wants, String> {
    let mut wants = Wants { dir: PathBuf::from("."), days: 14, all: false, atlas: None };
    let mut folder = false;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = || it.next().cloned().ok_or_else(|| format!("{arg} needs a value\n{USAGE}"));
        match arg.as_str() {
            "--days" => wants.days = value()?.parse::<u32>().map_err(|_| format!("--days needs a number\n{USAGE}"))?.into(),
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

/// `uw balance [folder]`.
pub fn cmd(args: &[String]) -> ExitCode {
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let wants = match parse(args) {
        Ok(wants) => wants,
        Err(message) => return crate::fail(&message),
    };
    let (atlas, tables) = match project(&wants.dir, wants.atlas.clone()) {
        Ok(found) => found,
        Err(message) => return crate::fail(&message),
    };
    let mine = Mine::of(&atlas, &tables.records);
    let game = super::robot::game(&atlas);
    uw_sim::with_big_stack(|| {
        let mut without = module(atlas.clone(), &game);
        let mut with = module(atlas, &tables.records);
        let own = |id: &str| wants.all || mine.records.contains(id);
        let mut odd = 0;
        for (title, told) in [("Troops", troops(&own, &with, &without)), ("Items", items(&own, &with, &without))] {
            if !told.lines.is_empty() {
                println!("{title}\n{}\n", told.lines.join("\n"));
                odd += told.odd;
            }
        }
        if wants.days > 0 {
            let (is, was) = (purse(&mut with, wants.days), purse(&mut without, wants.days));
            println!("Money\n    {} quiet days, the player doing nothing: {is:+} denars with your mod, {was:+} without it\n", wants.days);
        }
        match odd {
            0 => println!("Nothing of yours stands out from what the game has."),
            n => println!("{n} to look at again (marked !). They stand further out than eight of ten of the game's own do."),
        }
        println!("Strength is a rough sum of weapons, armour, health, skills, horse and shield; no fight was fought.");
    });
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blow_loses_to_armour_by_its_kind() {
        assert!(through(30.0, 1) > through(30.0, 0) && through(30.0, 2) > through(30.0, 0));
        assert_eq!(through(0.0, 0), 0.0);
        let light = ItemStats { swing_damage: 20, speed_rating: 100, weapon_length: 90, ..ItemStats::default() };
        let heavy = ItemStats { swing_damage: 40, ..light.clone() };
        assert!(blows(&heavy, 0.0, 1.0) > 2.0 * blows(&light, 0.0, 1.0));
    }

    #[test]
    fn the_game_itself_says_what_is_normal() {
        let names: Vec<String> = (0..40).map(|n| format!("troop {n}")).collect();
        let known = names.iter().enumerate().map(|(n, name)| (n as f64, 10.0 + n as f64 * if n % 2 == 0 { 1.0 } else { 1.1 }, name.as_str(), name.as_str())).collect();
        let measure = Measure::new(known);
        assert!(measure.normal.0 < 1.0 && measure.normal.1 > 1.0 && measure.normal.1 < 1.6, "{:?}", measure.normal);
        assert_eq!(measure.verdict(20.0, 31.0, "").unwrap().2, Verdict::Normal);
        assert_eq!(measure.verdict(20.0, 90.0, "").unwrap().2, Verdict::More);
        assert_eq!(measure.verdict(20.0, 5.0, "").unwrap().2, Verdict::Less);
        assert!(Measure::new(Vec::new()).verdict(1.0, 1.0, "").is_none());
    }
}
