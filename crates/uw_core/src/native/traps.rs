//! What the engine punishes (`kit-meta/traps.toml`): code that compiles and then crashes, breaks a save or quietly
//! does nothing. The table says how sure each one is and where that comes from; this looks for them in a block's
//! operations. Only the modder's own lines are looked at: the caller leaves out those that are Native's.
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use serde::Deserialize;

use super::{Arg, Native, Op};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// it can never work
    Error,
    Warning,
    /// looked at and left alone
    Silent,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trap {
    pub id: String,
    pub level: Level,
    /// `always`, `kit` or `native`: where the certainty comes from
    pub sure: String,
    pub source: String,
    /// operations that do not work in the tables of `not_in`; `*` stands for any letters
    #[serde(default)]
    pub ops: Vec<String>,
    #[serde(default)]
    pub not_in: Vec<String>,
    /// the only triggers of the other tables they work in
    #[serde(default)]
    pub only_on: Vec<f64>,
    /// the one thing of the game it is about
    #[serde(default)]
    pub thing: Option<String>,
    /// operations that are well known to work with fewer values than their signature has, and how many they need
    #[serde(default)]
    pub fewest: HashMap<String, usize>,
    pub what: String,
    pub instead: String,
}

/// The table, as it stands in the data file.
pub static TRAPS: LazyLock<Vec<Trap>> = LazyLock::new(|| {
    #[derive(Deserialize)]
    struct File {
        trap: Vec<Trap>,
    }
    toml::from_str::<File>(include_str!("../../../../kit-meta/traps.toml")).expect("kit-meta/traps.toml is read by the tests").trap
});

/// How many values each moment gives (`header_triggers.py`, and what Native itself reads).
const GIVES: [(i64, i64); 28] = [
    (-8, 1), (-15, 1), (-25, 1), (-26, 3), (-27, 3), (-28, 3), (-29, 1), (-40, 1), (-42, 2), (-43, 2), (-44, 2), (-45, 2), (-46, 1), (-47, 2),
    (-48, 2), (-50, 2), (-51, 1), (-52, 1), (-53, 3), (-54, 3), (-55, 2), (-56, 2), (-57, 2), (-58, 2), (-61, 1), (-62, 2), (-63, 2), (-64, 2),
];

/// Where a block stands.
#[derive(Debug, Clone, Default)]
pub struct Stands<'s> {
    pub table: &'s str,
    /// the `ti_…` it runs on
    pub on: Option<f64>,
    /// `script_…`, for a script
    pub script: Option<&'s str>,
    /// `mnu_…`, for what a menu does as it opens
    pub opens: Option<&'s str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub id: &'static str,
    pub error: bool,
    /// which operation of the block
    pub op: usize,
    pub message: String,
}

fn found(id: &str, op: usize, name: &str) -> Option<Found> {
    let trap = TRAPS.iter().find(|trap| trap.id == id)?;
    if trap.level == Level::Silent {
        return None;
    }
    let sure = match trap.sure.as_str() {
        "kit" => " (the game's own notes say so)",
        "native" => " (the game's own code never does it)",
        _ => "",
    };
    let message = format!("{}{sure}; {}", trap.what, trap.instead).replace("{0}", name);
    Some(Found { id: &trap.id, error: trap.level == Level::Error, op, message })
}

/// Does `name` fit `like`, where `*` is any letters?
fn fits(like: &str, name: &str) -> bool {
    match like.split_once('*') {
        None => like == name,
        Some((head, tail)) => name.strip_prefix(head).is_some_and(|rest| (0..=rest.len()).filter(|n| rest.is_char_boundary(*n)).any(|n| fits(tail, &rest[n..]))),
    }
}

/// What the signature `(name, <a>, <b>, [<c>])` cannot do without; what stands in `[ ]` may be left out.
fn needed<'s>(name: &str, signature: &'s str) -> Vec<&'s str> {
    let own = |rest: &&str| rest.trim_start().strip_prefix(name).is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_'));
    let Some(rest) = signature.split('(').skip(1).find(own) else { return Vec::new() };
    let takes = rest.split(')').next().unwrap_or("").split('[').next().unwrap_or("");
    takes.split('<').skip(1).filter_map(|part| part.split('>').next()).collect()
}

const FRACTIONS: [&str; 9] = ["store_sqrt", "store_pow", "store_sin", "store_cos", "store_tan", "store_asin", "store_acos", "store_atan", "store_atan2"];
/// A menu is left, or another opened, by one of these; a script may do it too.
const LEAVES: [&str; 5] = ["change_screen_", "jump_to_", "start_", "call_script", "finish_"];

/// Has the operation fewer values than it can do with? Then what it needs.
fn missing<'n>(native: &'n Native, op: &Op) -> Option<Vec<&'n str>> {
    let info = native.op_of(op.code)?;
    let needs = needed(&info.name, &info.signature);
    let few = TRAPS.iter().find(|trap| trap.id == "value-missing").and_then(|trap| trap.fewest.get(&info.name));
    (op.args.len() < few.copied().unwrap_or(needs.len())).then_some(needs)
}

/// The operations of the game's own code that lack a value: slips of its makers, and no fault of who has them in a file.
pub fn own_slips(native: &Native, ops: impl Iterator<Item = Op>) -> HashSet<Op> {
    ops.filter(|op| missing(native, op).is_some()).map(|op| nameless(&op)).collect()
}

/// `op` whatever its variables are called: the readable text gives some another name.
pub fn nameless(op: &Op) -> Op {
    let arg = |arg: &Arg| if matches!(arg, Arg::Str(name) if name.starts_with(':')) { Arg::Str(":".to_owned()) } else { arg.clone() };
    Op { code: op.code, args: op.args.iter().map(arg).collect() }
}

/// The traps in one block.
pub fn look(native: &Native, ops: &[Op], stands: &Stands) -> Vec<Found> {
    let names: Vec<&str> = ops.iter().map(|op| native.op_of(op.code).map_or("", |info| info.name.as_str())).collect();
    let mut out = Vec::new();
    let mut add = |id: &str, at: usize, name: &str| out.extend(found(id, at, name));
    let named = |arg: Option<&Arg>| match arg {
        Some(Arg::Str(name)) => name.clone(),
        _ => String::new(),
    };
    let number = |arg: Option<&Arg>| match arg {
        Some(Arg::Int(n)) if n.unsigned_abs() < 1 << 50 => Some(*n),
        _ => None,
    };
    let bare = |name: &str| native.atlas().game_name(name).map_or_else(|| name.split_once('_').map_or(name, |(_, rest)| rest).to_owned(), str::to_owned);

    let mut depth = 0usize;
    // the block may have ended before this line
    let mut may_stop = false;
    let mut gone: HashMap<String, usize> = HashMap::new();
    let mut locals: HashSet<&str> = HashSet::new();
    for (at, (op, name)) in ops.iter().zip(&names).enumerate() {
        let args = &op.args;
        locals.extend(args.iter().filter_map(|arg| if let Arg::Str(name) = arg { name.strip_prefix(':') } else { None }));
        if let Some(needs) = missing(native, op) {
            add("value-missing", at, &format!("{} ({}), and there {} only {}", needs.len(), needs.join(", ").replace('_', " "), if args.len() == 1 { "is" } else { "are" }, args.len()));
        }
        match *name {
            "else_try" | "else_try_begin" | "try_end" | "end_try" => {
                gone.retain(|_, inside| *inside < depth);
                if matches!(*name, "try_end" | "end_try") {
                    depth = depth.saturating_sub(1);
                }
            }
            "try_begin" => depth += 1,
            _ if name.starts_with("try_for_") => depth += 1,
            "store_div" | "val_div" | "store_mod" | "val_mod" if number(args.last()) == Some(0) => add("divide-by-zero", at, ""),
            "call_script" if depth == 0 && !may_stop && stands.script == Some(named(args.first()).as_str()) => add("calls-itself", at, &bare(&named(args.first()))),
            "jump_to_menu" if depth == 0 && !may_stop && stands.opens == Some(named(args.first()).as_str()) => add("menu-opens-itself", at, ""),
            "add_gold_to_party" if TRAPS.iter().any(|trap| trap.id == "gold-to-player-party" && trap.thing.as_deref() == Some(named(args.get(1)).as_str())) => add("gold-to-player-party", at, ""),
            "troop_is_wounded" => {
                let troop = named(args.first());
                let hero = native.atlas().constants.iter().find(|constant| constant.name == "tf_hero").and_then(|constant| constant.value.as_i64());
                let flags = native.atlas().tables.get("troops").and_then(|table| table.entries.iter().find(|entry| entry.id.as_deref() == Some(&troop))).and_then(|entry| entry.value.get(3)?.as_i64());
                if let (Some(hero), Some(flags)) = (hero, flags)
                    && flags & hero == 0
                {
                    add("wounded-not-hero", at, &bare(&troop));
                }
            }
            "scene_set_day_time" | "set_party_creation_random_limits" => {
                let (id, most) = if *name == "scene_set_day_time" { ("hour-of-the-day", 23) } else { ("party-size-limits", 100) };
                if let Some(wrong) = args.iter().filter_map(|arg| number(Some(arg))).find(|n| !(0..=most).contains(n)) {
                    add(id, at, &wrong.to_string());
                }
            }
            "val_clamp" | "store_random_in_range" => {
                if let (Some(low), Some(high)) = (number(args.get(1)), number(args.get(2)))
                    && high <= low
                {
                    add("empty-range", at, &format!("{low} to {high}"));
                }
            }
            "set_show_messages" if number(args.first()) == Some(0) && !names[at..].iter().zip(&ops[at..]).any(|(later, op)| *later == "set_show_messages" && number(op.args.first()) != Some(0)) => {
                add("messages-stay-off", at, "");
            }
            _ if name.starts_with("add_") && name.contains("_note_") => {
                if let Some(line) = number(args.get(1)).filter(|line| !(0..8).contains(line)) {
                    add("note-line", at, &line.to_string());
                }
            }
            _ if name.starts_with("store_trigger_param") => {
                let which = name.strip_prefix("store_trigger_param_").map_or_else(|| number(args.get(1)), |n| n.parse().ok());
                let gives = stands.on.and_then(|on| GIVES.iter().find(|(ti, _)| *ti as f64 == on)).map(|(_, gives)| *gives);
                if let (Some(which), Some(gives)) = (which, gives)
                    && which > gives
                {
                    add("trigger-has-no-such-value", at, &if gives == 1 { "one value".to_owned() } else { format!("{gives} values") });
                }
            }
            _ if FRACTIONS.contains(name) && !names.iter().any(|name| matches!(*name, "set_fixed_point_multiplier" | "convert_to_fixed_point")) => {
                add("fraction-size-not-set", at, name);
            }
            _ => {}
        }
        // a party that is gone, on the way straight on
        let asks = name.starts_with("party_") || name.contains("_party");
        if let Some(Arg::Str(party)) = args.iter().find(|arg| matches!(arg, Arg::Str(name) if gone.contains_key(name))) {
            if asks && !name.starts_with("store_") && !name.starts_with("try_for_") {
                add("used-after-removal", at, party.trim_start_matches([':', '$']));
            }
            gone.remove(party);
        }
        if *name == "remove_party" {
            let party = named(args.first());
            if party.starts_with("p_") {
                add("remove-fixed-party", at, &bare(&party));
            } else if !party.is_empty() {
                gone.insert(party, depth);
            }
        }
        may_stop |= depth == 0 && (native.op_of(op.code).is_some_and(|info| info.can_fail) || *name == "call_script" && !matches!(args.first(), Some(Arg::Str(script)) if !native.can_stop.contains(script)));

        for trap in TRAPS.iter().filter(|trap| trap.ops.iter().any(|like| fits(like, name))) {
            let here = trap.not_in.iter().any(|table| table == stands.table || table == "*");
            let on_another = !trap.only_on.is_empty() && stands.table == "mission_templates" && stands.on.is_some_and(|on| !trap.only_on.contains(&on));
            if here || on_another {
                add(&trap.id, at, name);
            }
        }
    }
    if locals.len() > 128 {
        add("too-many-names", 0, &locals.len().to_string());
    }
    out
}

/// A menu the player cannot leave: `opening` is what it does as it opens, `options` what each option does.
/// An option that is a door of the scene, or a menu told to close by itself, is for the caller to know.
pub fn no_way_out(native: &Native, opening: &[Op], options: &[Vec<Op>]) -> Option<Found> {
    let leaves = |ops: &[Op]| ops.iter().filter_map(|op| native.op_of(op.code)).any(|info| LEAVES.iter().any(|word| info.name.starts_with(word)));
    (!leaves(opening) && !options.iter().any(|ops| leaves(ops))).then(|| found("menu-without-way-out", 0, "")).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_trap_says_what_happens_and_where_it_is_known_from() {
        let mut ids = HashSet::new();
        for trap in TRAPS.iter() {
            assert!(ids.insert(&trap.id), "{} stands twice", trap.id);
            assert!(!trap.source.is_empty() && !trap.what.is_empty(), "{}", trap.id);
            assert!(["always", "kit", "native"].contains(&trap.sure.as_str()), "{}", trap.id);
            assert_eq!(trap.instead.is_empty(), trap.level == Level::Silent, "{}: what to write instead", trap.id);
            assert_eq!(trap.ops.is_empty(), trap.not_in.is_empty(), "{}", trap.id);
        }
        // the ones without `ops` are a rule here, and every rule here is in the file
        let rules = include_str!("traps.rs").split("mod tests").next().unwrap_or("");
        for trap in TRAPS.iter().filter(|trap| trap.ops.is_empty() && trap.level != Level::Silent) {
            assert!(rules.contains(&format!("\"{}\"", trap.id)), "no rule looks for {}", trap.id);
        }
    }

    #[test]
    fn a_star_is_any_letters() {
        assert!(fits("create_*_overlay_with_*", "create_mesh_overlay_with_item_id"));
        assert!(fits("agent_*", "agent_is_alive") && !fits("agent_*", "remove_agent"));
    }
}
