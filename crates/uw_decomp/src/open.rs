//! A module the game runs, read back into the tables Native's text is written from.
//!
//! The kit's words (operations, constants) are Native's; every record, variable and text is the module's own.
//! What the kit's writer throws away (names of local variables, of slots) is taken from Native where the module
//! still has Native's record.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use serde_json::Value as Json;
use uw_atlas::{Atlas, Entry};

use crate::txt::{menus, presentations, read_txt, records_a, records_b, records_c, scripts, triggers, TxtMod};

/// The files of a module, by the table each holds. `items` stands in `item_kinds1.txt` and on.
const FILES: &[(&str, &str)] = &[
    ("strings", "strings.txt"),
    ("skills", "skills.txt"),
    ("factions", "factions.txt"),
    ("info_pages", "info_pages.txt"),
    ("map_icons", "map_icons.txt"),
    ("quests", "quests.txt"),
    ("music", "music.txt"),
    ("skins", "skins.txt"),
    ("postfx_params", "postfx.txt"),
    ("sounds", "sounds.txt"),
    ("troops", "troops.txt"),
    ("parties", "parties.txt"),
    ("party_templates", "party_templates.txt"),
    ("scenes", "scenes.txt"),
    ("scene_props", "scene_props.txt"),
    ("meshes", "meshes.txt"),
    ("particle_systems", "particle_systems.txt"),
    ("animations", "actions.txt"),
    ("tableau_materials", "tableau_materials.txt"),
    ("scripts", "scripts.txt"),
    ("menus", "menus.txt"),
    ("mission_templates", "mission_templates.txt"),
    ("presentations", "presentations.txt"),
];

/// The tables of the module in `folder`, with the words of `native`.
pub fn module(native: &Atlas, folder: &Path) -> Result<Atlas, String> {
    let mut m = TxtMod::load(folder)?;
    if let Some(error) = m.read_errors.first() {
        return Err(error.clone());
    }
    // `"$first_time variable"` stands in some mods; a name is one word
    words(&mut m.variables);
    words(&mut m.dialog_states);
    let read = |file: &str| read_txt(&folder.join(file)).map_err(|e| format!("{}: {e}", folder.join(file).display()));
    let mut texts = HashMap::new();
    for (table, file) in FILES {
        texts.insert(*table, read(file)?);
    }
    for (table, _) in FILES {
        let ids = ids(table, &texts[table]).map_err(|message| format!("{table}: {message}"))?;
        m.set_ids(table, ids);
    }
    let mut records: BTreeMap<String, Vec<(String, Json)>> = BTreeMap::new();
    // items first: every other table may name one
    for all in [records_b::parse_all, records_a::parse_all, records_c::parse_all] {
        let before = m.ids.clone();
        records.extend(all(&mut m)?);
        // code names a script `script_x` and a menu `mnu_x`
        for table in ["scripts", "menus", "mission_templates"] {
            if let Some(ids) = before.get(table) {
                m.set_ids(table, ids.clone());
            }
        }
    }
    type Parse = fn(&str, &TxtMod) -> Result<Vec<(String, Json)>, String>;
    let code: [(&str, &str, Parse); 7] = [
        ("scripts", "scripts.txt", scripts::parse_script_records),
        ("menus", "menus.txt", menus::parse_menu_records),
        ("dialogs", "conversation.txt", menus::parse_dialog_records),
        ("simple_triggers", "simple_triggers.txt", triggers::parse_simple_trigger_records),
        ("triggers", "triggers.txt", triggers::parse_trigger_records),
        ("mission_templates", "mission_templates.txt", triggers::parse_mission_template_records),
        ("presentations", "presentations.txt", presentations::parse_presentation_records),
    ];
    for (table, file, parse) in code {
        records.insert(table.to_owned(), parse(&read(file)?, &m).map_err(|message| format!("{file}: {message}"))?);
    }

    // `0.000000` says nothing of how it was typed; a trigger's times are typed as whole numbers
    for (_, mission) in records.get_mut("mission_templates").into_iter().flatten() {
        parts(mission).and_then(|parts| parts.get_mut(5)).and_then(self::parts).into_iter().flatten().for_each(whole_times);
    }
    records.get_mut("triggers").into_iter().flatten().for_each(|(_, trigger)| whole_times(trigger));

    let mut out = native.clone();
    out.globals = m.variables.clone();
    for (name, table) in &mut out.tables {
        let Some(found) = records.remove(name) else { return Err(format!("{name}: the module has none")) };
        table.entries = entries(table.id_prefix.as_deref(), name, found, &native.tables[name].entries);
    }
    // a range of Native's whose end the module does not have says nothing
    let known: HashSet<String> = out.tables.values().flat_map(|table| {
        let tag = table.ref_tag.clone().unwrap_or_default();
        table.entries.iter().filter_map(move |entry| Some(format!("{tag}_{}", entry.name.as_deref()?.to_lowercase())))
    }).collect();
    let stands = |value: &Json| value.as_str().is_none_or(|value| known.contains(&value.to_lowercase()));
    out.ranges.retain(|range| stands(&range.value));
    out.constants.retain(|constant| stands(&constant.value));
    out.hooks = out.tables["scripts"].entries.iter().filter_map(|entry| entry.name.clone()).filter(|name| name.starts_with("game_")).collect();
    Ok(out.reindexed())
}

/// Makes every name one word, each still its own.
pub fn words(names: &mut [String]) {
    let is_word = |name: &str| name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    let mut seen: HashSet<String> = names.iter().filter(|name| is_word(name)).cloned().collect();
    for name in names.iter_mut().filter(|name| !is_word(name)) {
        let mut word: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        while !seen.insert(word.clone()) {
            word.push('_');
        }
        *name = word;
    }
}

fn parts(value: &mut Json) -> Option<&mut Vec<Json>> {
    match value {
        Json::Array(parts) => Some(parts),
        Json::Object(map) => map.get_mut("list")?.as_array_mut(),
        _ => None,
    }
}

fn whole_times(trigger: &mut Json) {
    for time in parts(trigger).into_iter().flatten().take(3) {
        if let Some(whole) = time.as_f64().filter(|time| time.fract() == 0.0 && (0.0..1e7).contains(time)) {
            *time = Json::from(whole as i64);
        }
    }
}

/// The names a table's records have in code, in order.
fn ids(table: &str, text: &str) -> Result<Vec<String>, String> {
    let tagged = |tag: &str, prefix: &str, ids: Vec<String>| ids.into_iter().map(|id| format!("{tag}{}", id.strip_prefix(prefix).unwrap_or(&id))).collect();
    Ok(match table {
        "strings" => records_a::ids_strings(text)?,
        "skills" => records_a::ids_skills(text)?,
        "factions" => records_a::ids_factions(text)?,
        "info_pages" => records_a::ids_info_pages(text)?,
        "map_icons" => records_a::ids_map_icons(text)?,
        "quests" => records_a::ids_quests(text)?,
        "music" => records_a::ids_music(text)?,
        "skins" => records_a::ids_skins(text)?,
        "postfx_params" => records_a::ids_postfx_params(text)?,
        "sounds" => records_a::ids_sounds(text)?,
        "troops" => records_b::ids_troops(text),
        "parties" => records_b::ids_parties(text),
        "party_templates" => records_b::ids_party_templates(text),
        "scenes" => records_c::ids_scenes(text),
        "scene_props" => records_c::ids_scene_props(text),
        "meshes" => records_c::ids_meshes(text),
        "particle_systems" => records_c::ids_particle_systems(text),
        "animations" => records_c::ids_animations(text),
        "tableau_materials" => records_c::ids_tableau_materials(text),
        "presentations" => presentations::presentation_ids(text),
        "scripts" => tagged("script_", "script_", scripts::script_ids(text)),
        "menus" => tagged("mnu_", "menu_", menus::menu_ids(text)),
        "mission_templates" => tagged("mt_", "mst_", triggers::mission_template_ids(text)),
        _ => unreachable!("a table of FILES"),
    })
}

fn items(value: &Json) -> Option<&Vec<Json>> {
    value.as_array().or_else(|| value.get("list")?.as_array())
}

pub(crate) fn entries(prefix: Option<&str>, table: &str, found: Vec<(String, Json)>, native: &[Entry]) -> Vec<Entry> {
    let name_of = |value: &Json| prefix.and(items(value)?.first()?.as_str().map(str::to_owned));
    let mut left: HashMap<String, usize> = HashMap::new();
    for (_, value) in &found {
        *left.entry(name_of(value).unwrap_or_default().to_lowercase()).or_default() += 1;
    }
    let total = left.clone();
    let mut same: HashMap<String, Vec<&Entry>> = HashMap::new();
    for entry in native.iter().rev() {
        let key = entry.name.clone().or_else(|| entry.id.clone()).unwrap_or_else(|| entry.index.to_string());
        same.entry(key).or_default().push(entry);
    }
    found.into_iter().enumerate().map(|(index, (id, value))| {
        let name = name_of(&value);
        let key = name.clone().unwrap_or_default().to_lowercase();
        let (mut dup, mut last) = (None, true);
        if name.is_some() && total[&key] > 1 {
            let left = left.get_mut(&key).expect("counted above");
            dup = u32::try_from(total[&key] - *left + 1).ok();
            *left -= 1;
            last = *left == 0;
        }
        let id = match prefix {
            Some(prefix) => last.then(|| format!("{prefix}{key}")),
            None => (table == "dialogs").then_some(id),
        };
        let twin = same.get_mut(&name.clone().or_else(|| id.clone()).unwrap_or_else(|| index.to_string())).and_then(Vec::pop);
        let names = twin.map(|twin| names(twin, &value)).unwrap_or_default();
        Entry { index, name, id, dup, line: None, value, names }
    }).collect()
}

/// The names Native's source gives the parts of its record, where the module's has the same part.
fn names(native: &Entry, value: &Json) -> BTreeMap<String, String> {
    fn part<'v>(value: &'v Json, path: &str) -> Option<&'v Json> {
        path.split('.').try_fold(value, |value, n| items(value)?.get(n.parse::<usize>().ok()?))
    }
    native.names.iter().filter(|(path, _)| part(&native.value, path).is_some_and(|own| part(value, path) == Some(own))).map(|(path, name)| (path.clone(), name.clone())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A module read and written again is the same module. `UW_OPEN` names another folder to try.
    #[test]
    fn a_module_opened_and_written_is_the_same_module() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target");
        let folder = std::env::var("UW_OPEN").map_or_else(|_| Path::new(root).join("uw-build/mod5/staging/out"), Into::into);
        let Ok(native) = Atlas::from_path(format!("{root}/uw-staging/atlas.json")) else { return };
        if !folder.is_dir() {
            return;
        }
        let read = module(&native, &folder).expect("the module opens");
        let records = read.tables.iter().map(|(name, table)| (name.clone(), table.entries.iter().map(|entry| entry.value.clone()).collect())).collect();
        let file = |name: &str| std::fs::read(folder.join(name)).unwrap_or_default();
        let kept = crate::txt::write::Kept::read(Some(&file("variables.txt")), Some(&file("quick_strings.txt")));
        let written = crate::txt::write::module(&read, &records, &kept).expect("the module is written");
        println!("{} problems {:#?}", written.problems.len(), written.problems.iter().take(6).collect::<Vec<_>>());
        let mut other = Vec::new();
        for (name, own) in written.files.iter().filter(|(name, _)| !matches!(*name, "variable_uses.txt" | "tag_uses.txt")) {
            // a file saved on another machine may break its lines the other way
            let [own, was] = [own.clone(), file(name)].map(|text| text.into_iter().filter(|byte| *byte != b'\r').collect::<Vec<u8>>());
            if own != was {
                let at = own.iter().zip(&was).position(|(a, b)| a != b).unwrap_or(own.len().min(was.len()));
                let part = |all: &[u8]| String::from_utf8_lossy(&all[at.saturating_sub(90).min(all.len())..(at + 60).min(all.len())]).into_owned();
                println!("{name}: {} / {} bytes, first at {at}\n   own {:?}\n   was {:?}", own.len(), was.len(), part(&own), part(&was));
                other.push(*name);
            }
        }
        assert!(other.is_empty(), "{other:?}");
    }
}
