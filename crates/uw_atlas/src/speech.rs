//! What UW calls the kit's own variables and numbers: `talk_troop` for `$g_talk_troop`, `occupation.kingdom_hero`
//! for `slto_kingdom_hero`. The values stay the kit's; only the names a person reads and writes are others.
//! A name is never made up: it is the kit's, with the part that says which list it is from as a word of its own.

use std::collections::HashMap;

use crate::Atlas;

/// The kit's prefix, and the word UW has for that list. The longest prefix that fits counts.
const LISTS: &[(&str, &str)] = &[
    ("ACHIEVEMENT_", "achievement"),
    ("abm_", "arena_visit"),
    ("acf_", "anim_flag"),
    ("af_", "outfit"),
    ("ai_bhvr_", "behavior"),
    ("aif_", "spawn_ai"),
    ("amf_", "anim"),
    ("aordr_", "fire_order"),
    ("arf_", "frame_flag"),
    ("argument_", "argument"),
    ("btactic_", "battle_tactic"),
    ("ca_", "attribute"),
    ("cb2_", "childhood"),
    ("cb3_", "youth"),
    ("cb4_", "parting"),
    ("cb_", "father"),
    ("courtship_", "courtship"),
    ("ctm_", "class"),
    ("ek_", "equip_slot"),
    ("enctype_", "encounter"),
    ("gk_", "game_key"),
    ("grc_", "group"),
    ("imod_", "modifier"),
    ("ixmesh_", "item_mesh"),
    ("imodbit_", "modifier_bit"),
    ("itp_", "item_flag"),
    ("itp_type_", "item_type"),
    ("key_", "key"),
    ("logent_", "log"),
    ("lrep_", "personality"),
    ("mordr_", "order"),
    ("mtf_sit_", "music_situation"),
    ("mtef_", "spawn"),
    ("multi_item_class_type_", "item_class"),
    ("multiplayer_event_", "net_event"),
    ("multiplayer_game_type_", "game_type"),
    ("npc_mission_", "companion_mission"),
    ("pclash_penalty_", "clash_penalty"),
    ("pf_", "party_flag"),
    ("pis_", "player_icon"),
    ("pp_history_", "companion_history"),
    ("reinforcement_cost_", "reinforcement_cost"),
    ("rordr_", "ride_order"),
    ("rt_", "terrain"),
    ("sf_", "sound_flag"),
    ("sfai_", "faction_plan"),
    ("sfs_", "faction_state"),
    ("slto_", "occupation"),
    ("spai_", "party_plan"),
    ("spf_", "spawn_point"),
    ("spt_", "party_type"),
    ("svs_", "village_state"),
    ("tc_", "context"),
    ("tcm_", "town_visit"),
    ("tms_", "morality_state"),
    ("tmt_", "morality"),
    ("voice_", "voice"),
    ("walkert_", "walker"),
    ("wordr_", "weapon_order"),
];

/// Is this the name of a list, so that `list.name` is one of the kit's numbers?
pub fn is_list(word: &str) -> bool {
    matches!(word, "gender" | "text_style") || LISTS.iter().any(|(_, list)| *list == word)
}

/// `(list, name)` of a kit constant.
fn parted(kit: &str, module: &str) -> Option<(&'static str, String)> {
    if matches!(kit, "tf_male" | "tf_female") {
        return Some(("gender", kit[3..].to_owned()));
    }
    if module == "header_presentations" && kit.starts_with("tf_") {
        return Some(("text_style", kit[3..].to_owned()));
    }
    let (prefix, list) = LISTS.iter().filter(|(prefix, _)| kit.starts_with(prefix)).max_by_key(|(prefix, _)| prefix.len())?;
    Some((list, kit[prefix.len()..].to_lowercase()))
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Speech {
    /// the kit's name -> UW's
    said: HashMap<String, String>,
    /// UW's name -> the kit's
    meant: HashMap<String, String>,
    said_globals: HashMap<String, String>,
    meant_globals: HashMap<String, String>,
}

impl Atlas {
    /// From now on this atlas knows UW's names too, and [`Atlas::said`] answers with them. `taken` tells what a
    /// variable cannot be called, because code means something else by it.
    pub fn speak(&mut self, taken: &dyn Fn(&str) -> bool) {
        let mut speech = Speech::default();
        for constant in &self.constants {
            let Some((list, name)) = parted(&constant.name, &constant.module) else { continue };
            if !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
                continue;
            }
            let said = format!("{list}.{name}");
            if speech.meant.get(&said).is_some_and(|kit| *kit != constant.name) {
                continue;
            }
            speech.meant.insert(said.clone(), constant.name.clone());
            speech.said.insert(constant.name.clone(), said);
        }
        for kit in &self.globals {
            let Some(short) = kit.strip_prefix("g_") else { continue };
            let free = |name: &str| !self.has_global(name) && !taken(name) && name.starts_with(|c: char| c.is_ascii_alphabetic());
            let the = format!("the_{short}");
            if let Some(said) = [short, the.as_str()].into_iter().find(|name| free(name)) {
                speech.meant_globals.insert(said.to_owned(), kit.clone());
                speech.said_globals.insert(kit.clone(), said.to_owned());
            }
        }
        self.speech = Some(speech);
    }

    pub fn speaks(&self) -> bool {
        self.speech.is_some()
    }

    /// What to call a kit constant.
    pub fn said<'s>(&'s self, kit: &'s str) -> &'s str {
        self.speech.as_ref().and_then(|speech| speech.said.get(kit)).map_or(kit, String::as_str)
    }

    /// What to call a kit variable (without `$`).
    pub fn said_global<'s>(&'s self, kit: &'s str) -> &'s str {
        self.speech.as_ref().and_then(|speech| speech.said_globals.get(kit)).map_or(kit, String::as_str)
    }

    /// The kit's variable behind a name, the kit's own or UW's.
    pub fn global<'s>(&'s self, name: &'s str) -> Option<&'s str> {
        if self.has_global(name) {
            return Some(name);
        }
        self.speech.as_ref()?.meant_globals.get(name).map(String::as_str)
    }

    /// The kit's name of one of UW's (`occupation.kingdom_hero`).
    pub(crate) fn meant(&self, name: &str) -> Option<&str> {
        self.speech.as_ref()?.meant.get(name).map(String::as_str)
    }
}
