//! Hardwired placeholder generation for `base = "empty"` builds (ROADMAP I3, SAL-C12).
//!
//! The engine reads 61 records by position, not by name, so a from-scratch mod must still carry
//! them, in order, at the head of each table. This module enumerates exactly those 61 — identities
//! only, taken from `kit-meta/hardwired.toml` (checked by the tests below against that file on
//! disk) — plus the field content a placeholder may carry without inventing anything:
//!
//! - identity: table, kind, engine id, UW name, position, kit evidence, certainty;
//! - content: the record schema's own `default` column (`kit-meta/records/<table>.toml`, via
//!   [`uw_atlas::RecordSchema`]) and nothing else. Fields the schema marks required (no default,
//!   not optional) are reported as required, never filled with a guessed value; the integrator
//!   fills the schema's `id` field from [`HardwiredPlaceholder::engine_id`], which is identity,
//!   not invention.
//!
//! Two neighbours in `hardwired.toml` are *not* part of the 61 and are exposed separately:
//! animations (one anchor record, `anim_stand`, under a whole-table `fill = "kit"` rule — all
//! 670 positions are inherited from the kit) and the 15 fixed dialog states
//! (`process_dialogs.py:68`), which are states, not table records.
//!
//! Skills are the one table whose hardwired positions are not contiguous: the 22 named skills
//! sit at positions 0,1,2, 8..17, 23..27, 33..36, with reserved skills (and persuasion/looting,
//! which the kit's hardcoded list does not name) between them. The positions below are the kit's;
//! gaps are kept visible rather than renumbered away.
//!
//! Wiring is the integrator's: declare the module and feed the placeholders (minus the ones the
//! user defines, see [`effective_placeholders`]) into the empty-base table lists, in
//! [`placeholders_for_table`] order, ahead of the user's own records.

use std::collections::HashMap;
#[cfg(test)]
use std::sync::OnceLock;

#[cfg(test)]
use uw_atlas::RecordSchema;

/// One hardwired record the engine expects by position (`kit-meta/hardwired.toml` `[[record]]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HardwiredPlaceholder {
    /// Atlas table name (`troops`, `items`, …).
    pub table: &'static str,
    /// Singular record word from the table schema (`troop`, `item`, …).
    pub kind: &'static str,
    /// Engine id as the kit writes it (`trp_player`, `menu_start_phase_2`, …).
    pub engine_id: &'static str,
    /// The same record under its UW name: the engine id without the schema's `id_prefix`
    /// (`player`, `start_phase_2`, …) — the name a user's `new <kind>.<uw_name>` definition
    /// replaces this placeholder with.
    pub uw_name: &'static str,
    /// Index in the kit's `ID_<table>.py` (`position` in `hardwired.toml`).
    pub position: usize,
    /// Kit evidence line (`module_troops.py:258`); the file is rooted at `Module_system 1.171/`.
    pub evidence: &'static str,
    /// `comment` when a kit comment marks exactly this boundary, `inferred` when read from
    /// other kit evidence (only `menu_start_phase_2`).
    pub certainty: &'static str,
}

const fn ph(
    table: &'static str,
    kind: &'static str,
    engine_id: &'static str,
    uw_name: &'static str,
    position: usize,
    evidence: &'static str,
    certainty: &'static str,
) -> HardwiredPlaceholder {
    HardwiredPlaceholder { table, kind, engine_id, uw_name, position, evidence, certainty }
}

/// The 61 hardwired placeholders, grouped by table in `hardwired.toml` order and by ascending
/// kit position within each table (skills: engineer at 8 sits between prisoner_management at 2
/// and first_aid at 9, as the kit numbers them). Animations are excluded: see
/// [`ANIMATIONS_ANCHOR_ENGINE_ID`].
pub const HARDWIRED_PLACEHOLDERS: &[HardwiredPlaceholder] = &[
    // Troops — module_troops.py:258 (4 records, ID_troops.py:1-4).
    ph("troops", "troop", "trp_player", "player", 0, "module_troops.py:258", "comment"),
    ph("troops", "troop", "trp_multiplayer_profile_troop_male", "multiplayer_profile_troop_male", 1, "module_troops.py:258", "comment"),
    ph("troops", "troop", "trp_multiplayer_profile_troop_female", "multiplayer_profile_troop_female", 2, "module_troops.py:258", "comment"),
    ph("troops", "troop", "trp_temp_troop", "temp_troop", 3, "module_troops.py:258", "comment"),
    // Items — module_items.py:73 (17 records, ID_items.py:1-17). The wider second marker at
    // module_items.py:223 (125 items, item_codes.h) is deliberately not locked here.
    ph("items", "item", "itm_no_item", "no_item", 0, "module_items.py:73", "comment"),
    ph("items", "item", "itm_tutorial_spear", "tutorial_spear", 1, "module_items.py:73", "comment"),
    ph("items", "item", "itm_tutorial_club", "tutorial_club", 2, "module_items.py:73", "comment"),
    ph("items", "item", "itm_tutorial_battle_axe", "tutorial_battle_axe", 3, "module_items.py:73", "comment"),
    ph("items", "item", "itm_tutorial_arrows", "tutorial_arrows", 4, "module_items.py:73", "comment"),
    ph("items", "item", "itm_tutorial_bolts", "tutorial_bolts", 5, "module_items.py:73", "comment"),
    ph("items", "item", "itm_tutorial_short_bow", "tutorial_short_bow", 6, "module_items.py:73", "comment"),
    ph("items", "item", "itm_tutorial_crossbow", "tutorial_crossbow", 7, "module_items.py:73", "comment"),
    ph("items", "item", "itm_tutorial_throwing_daggers", "tutorial_throwing_daggers", 8, "module_items.py:73", "comment"),
    ph("items", "item", "itm_tutorial_saddle_horse", "tutorial_saddle_horse", 9, "module_items.py:73", "comment"),
    ph("items", "item", "itm_tutorial_shield", "tutorial_shield", 10, "module_items.py:73", "comment"),
    ph("items", "item", "itm_tutorial_staff_no_attack", "tutorial_staff_no_attack", 11, "module_items.py:73", "comment"),
    ph("items", "item", "itm_tutorial_staff", "tutorial_staff", 12, "module_items.py:73", "comment"),
    ph("items", "item", "itm_tutorial_sword", "tutorial_sword", 13, "module_items.py:73", "comment"),
    ph("items", "item", "itm_tutorial_axe", "tutorial_axe", 14, "module_items.py:73", "comment"),
    ph("items", "item", "itm_tutorial_dagger", "tutorial_dagger", 15, "module_items.py:73", "comment"),
    ph("items", "item", "itm_horse_meat", "horse_meat", 16, "module_items.py:73", "comment"),
    // Factions — module_factions.py:24 (3 records, ID_factions.py:1-3).
    ph("factions", "faction", "fac_no_faction", "no_faction", 0, "module_factions.py:24", "comment"),
    ph("factions", "faction", "fac_commoners", "commoners", 1, "module_factions.py:24", "comment"),
    ph("factions", "faction", "fac_outlaws", "outlaws", 2, "module_factions.py:24", "comment"),
    // Parties — module_parties.py:47 (3 records, ID_parties.py:1-3).
    ph("parties", "party", "p_main_party", "main_party", 0, "module_parties.py:47", "comment"),
    ph("parties", "party", "p_temp_party", "temp_party", 1, "module_parties.py:47", "comment"),
    ph("parties", "party", "p_camp_bandits", "camp_bandits", 2, "module_parties.py:47", "comment"),
    // Party templates — module_party_templates.py:33 (4 records, ID_party_templates.py:1-4).
    ph("party_templates", "party_template", "pt_none", "none", 0, "module_party_templates.py:33", "comment"),
    ph("party_templates", "party_template", "pt_rescued_prisoners", "rescued_prisoners", 1, "module_party_templates.py:33", "comment"),
    ph("party_templates", "party_template", "pt_enemy", "enemy", 2, "module_party_templates.py:33", "comment"),
    ph("party_templates", "party_template", "pt_hero_party", "hero_party", 3, "module_party_templates.py:33", "comment"),
    // Strings — module_strings.py:7 (4 records, ID_strings.py:1-4).
    ph("strings", "string", "str_no_string", "no_string", 0, "module_strings.py:7", "comment"),
    ph("strings", "string", "str_empty_string", "empty_string", 1, "module_strings.py:7", "comment"),
    ph("strings", "string", "str_yes", "yes", 2, "module_strings.py:7", "comment"),
    ph("strings", "string", "str_no", "no", 3, "module_strings.py:7", "comment"),
    // Mission templates — module_mission_templates.py:1549 (2 records, ID_mission_templates.py:1-2).
    ph("mission_templates", "mission_template", "mst_town_default", "town_default", 0, "module_mission_templates.py:1549", "comment"),
    ph("mission_templates", "mission_template", "mst_conversation_encounter", "conversation_encounter", 1, "module_mission_templates.py:1549", "comment"),
    // Skills — module_skills.py:14 lists 22 named skills; positions are the ID_skills.py values
    // (the bracketed numbers in the kit comment are the game's own skill numbers, not indexes).
    ph("skills", "skill", "skl_trade", "trade", 0, "module_skills.py:14", "comment"),
    ph("skills", "skill", "skl_leadership", "leadership", 1, "module_skills.py:14", "comment"),
    ph("skills", "skill", "skl_prisoner_management", "prisoner_management", 2, "module_skills.py:14", "comment"),
    ph("skills", "skill", "skl_engineer", "engineer", 8, "module_skills.py:14", "comment"),
    ph("skills", "skill", "skl_first_aid", "first_aid", 9, "module_skills.py:14", "comment"),
    ph("skills", "skill", "skl_surgery", "surgery", 10, "module_skills.py:14", "comment"),
    ph("skills", "skill", "skl_wound_treatment", "wound_treatment", 11, "module_skills.py:14", "comment"),
    ph("skills", "skill", "skl_inventory_management", "inventory_management", 12, "module_skills.py:14", "comment"),
    ph("skills", "skill", "skl_spotting", "spotting", 13, "module_skills.py:14", "comment"),
    ph("skills", "skill", "skl_pathfinding", "pathfinding", 14, "module_skills.py:14", "comment"),
    ph("skills", "skill", "skl_tactics", "tactics", 15, "module_skills.py:14", "comment"),
    ph("skills", "skill", "skl_tracking", "tracking", 16, "module_skills.py:14", "comment"),
    ph("skills", "skill", "skl_trainer", "trainer", 17, "module_skills.py:14", "comment"),
    ph("skills", "skill", "skl_horse_archery", "horse_archery", 23, "module_skills.py:14", "comment"),
    ph("skills", "skill", "skl_riding", "riding", 24, "module_skills.py:14", "comment"),
    ph("skills", "skill", "skl_athletics", "athletics", 25, "module_skills.py:14", "comment"),
    ph("skills", "skill", "skl_shield", "shield", 26, "module_skills.py:14", "comment"),
    ph("skills", "skill", "skl_weapon_master", "weapon_master", 27, "module_skills.py:14", "comment"),
    ph("skills", "skill", "skl_power_draw", "power_draw", 33, "module_skills.py:14", "comment"),
    ph("skills", "skill", "skl_power_throw", "power_throw", 34, "module_skills.py:14", "comment"),
    ph("skills", "skill", "skl_power_strike", "power_strike", 35, "module_skills.py:14", "comment"),
    ph("skills", "skill", "skl_ironflesh", "ironflesh", 36, "module_skills.py:14", "comment"),
    // Menus — module_game_menus.py:35 (position 0, comment) and :55 (position 1, inferred).
    ph("menus", "menu", "menu_start_game_0", "start_game_0", 0, "module_game_menus.py:35", "comment"),
    ph("menus", "menu", "menu_start_phase_2", "start_phase_2", 1, "module_game_menus.py:55", "inferred"),
];

/// How many placeholders there are: 62 `[[record]]` entries in `hardwired.toml` minus the one
/// animations anchor, which a whole-table `fill = "kit"` rule covers instead.
#[cfg(test)]
pub const HARDWIRED_PLACEHOLDER_COUNT: usize = 61;

/// The tables carrying placeholders, in `hardwired.toml` order.
#[cfg(test)]
pub const HARDWIRED_TABLES: &[&str] = &[
    "troops",
    "items",
    "factions",
    "parties",
    "party_templates",
    "strings",
    "mission_templates",
    "skills",
    "menus",
];

/// The single animations record `hardwired.toml` lists (position 0). It is an anchor for the
/// whole-table rule below, not one of the 61 placeholders: `module_animations.py:77` fixes all
/// 670 animation positions, so an empty base inherits the kit's table wholesale.
#[cfg(test)]
pub const ANIMATIONS_ANCHOR_ENGINE_ID: &str = "anim_stand";

/// The animations table rule's fill (`hardwired.toml` `[[table_rule]]`, `module_animations.py:77`):
/// empty-base mods inherit kit positions; no placeholder is generated per record.
#[cfg(test)]
pub const ANIMATIONS_FILL: &str = "kit";

/// One of the 15 dialog states the kit compiler pre-seeds (`process_dialogs.py:68`). States are
/// matched by index in the engine; they are not table records, so they sit outside the 61.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DialogState {
    pub name: &'static str,
    pub position: usize,
    pub evidence: &'static str,
}

#[cfg(test)]
const fn ds(name: &'static str, position: usize) -> DialogState {
    DialogState { name, position, evidence: "process_dialogs.py:68" }
}

/// The 15 fixed dialog states, in kit order.
#[cfg(test)]
pub const DIALOG_STATES: &[DialogState] = &[
    ds("start", 0),
    ds("party_encounter", 1),
    ds("prisoner_liberated", 2),
    ds("enemy_defeated", 3),
    ds("party_relieved", 4),
    ds("event_triggered", 5),
    ds("close_window", 6),
    ds("trade", 7),
    ds("exchange_members", 8),
    ds("trade_prisoners", 9),
    ds("buy_mercenaries", 10),
    ds("view_char", 11),
    ds("training", 12),
    ds("member_chat", 13),
    ds("prisoner_chat", 14),
];

/// Every placeholder, in generation order (table order, then ascending kit position).
#[cfg(test)]
pub fn placeholders() -> &'static [HardwiredPlaceholder] {
    HARDWIRED_PLACEHOLDERS
}

/// The placeholders of one table, in ascending kit position — the order they take at the head
/// of that table's list in an empty base.
pub fn placeholders_for_table(table: &str) -> Vec<&'static HardwiredPlaceholder> {
    let mut out: Vec<&'static HardwiredPlaceholder> =
        HARDWIRED_PLACEHOLDERS.iter().filter(|p| p.table == table).collect();
    out.sort_by_key(|p| p.position);
    out
}

/// The placeholder with this engine id (`trp_player`), in any table.
#[cfg(test)]
pub fn placeholder_by_engine_id(engine_id: &str) -> Option<&'static HardwiredPlaceholder> {
    HARDWIRED_PLACEHOLDERS.iter().find(|p| p.engine_id == engine_id)
}

/// The placeholder a user's `new <kind>.<uw_name>` definition replaces (`troops`, `player`).
#[cfg(test)]
pub fn placeholder_by_uw_name(table: &str, uw_name: &str) -> Option<&'static HardwiredPlaceholder> {
    HARDWIRED_PLACEHOLDERS.iter().find(|p| p.table == table && p.uw_name == uw_name)
}

/// The placeholder at `position` in `table` — the record the engine reads at that index.
#[cfg(test)]
pub fn placeholder_by_position(table: &str, position: usize) -> Option<&'static HardwiredPlaceholder> {
    HARDWIRED_PLACEHOLDERS.iter().find(|p| p.table == table && p.position == position)
}

/// True when `engine_id` is a hardwired record of `table`.
#[cfg(test)]
pub fn is_hardwired(table: &str, engine_id: &str) -> bool {
    HARDWIRED_PLACEHOLDERS.iter().any(|p| p.table == table && p.engine_id == engine_id)
}

/// True when a user definition `(table, name)` replaces `placeholder`. The name may be the UW
/// name (`player`) or the engine id (`trp_player`); the table must match.
#[cfg(test)]
pub fn user_replaces(placeholder: &HardwiredPlaceholder, table: &str, name: &str) -> bool {
    placeholder.table == table && (placeholder.uw_name == name || placeholder.engine_id == name)
}

/// The placeholders an empty-base build actually generates: all 61 except the ones the user
/// defines themselves under the same table and name (ROADMAP I3: the user's record takes the
/// placeholder's place, in its slot). Order is preserved.
#[cfg(test)]
pub fn effective_placeholders(user_defined: &[(&str, &str)]) -> Vec<&'static HardwiredPlaceholder> {
    HARDWIRED_PLACEHOLDERS
        .iter()
        .filter(|p| !user_defined.iter().any(|(table, name)| user_replaces(p, table, name)))
        .collect()
}

/// Whole-record seeds for the tables whose pilot values are designed (Tur2-T10/T14;
/// design in `docs/bilgi/bos-taban-kayit-tasarimi.md`, option A):
///
/// - **strings** (4 records, 2 text fields): `field_1` is the record's positional name,
///   taken from the engine id without its `str_` prefix (identity, like the schema `id`
///   fill); `field_2` is empty except `str_no_string`, whose kit placeholder text
///   (`module_strings.py:7`) is the one deliberate carry-over.
/// - **skills** (42 positions 0..=41): the kit reads skills by list index (`module_skills.py:14-36`,
///   hardcoded list `:14-36`, definitions `:41-84`, `header_skills.py:9-50`,
///   `process_skills.py:19-20`), and `process_skills.py` writes each row
///   as five space-separated fields: `skl_<id> <Name> <flags> <max> <description>`. An empty
///   description omits the fifth token, so the engine's whitespace reader shifts into the next
///   row (the same failure as the empty strings text, strings.txt comment below) — the 2026-12-18
///   owner's "skills.txt ile ilgili rgl_error" at New Game. Every position therefore carries the
///   kit's own `module_skills.py` row: display name, flags, maximum level and non-empty
///   description (the values `process_skills.py` writes for Native's skills.txt). The hardwired
///   named skills keep their kit indexes; reserved/persuasion/looting fillers are at their places.
/// - **factions** (34 positions, Tur5-T19 designed, Tur7-T25 wired): the kit reads factions
///   by list index and other tables reference them by name (`fac_kingdom_2`, … in items'
///   `sold_in`), so seeding only the 3 hardwired records broke the build (T19's measured
///   wall). Like skills, every atlas position 0..=33 is seeded with its token identity:
///   `[token, token, 0, 0, [], []]` — id/name carry the token, `faction_flags = 0`,
///   documented pilot-zero `coherence`, schema-default `relations = []`, `ranks = []`,
///   optional color omitted. The 3 hardwired records sit at their kit places (0,1,2);
///   the other 31 are the atlas fillers. I1 judges the in-game meaning.
/// - **items** (620 positions, Tur8-T29 wiring of the T27 reference-fill design): other
///   tables reference 404+ distinct `itm_` names, so the whole atlas list is seeded by token
///   identity — `[token, token, [], 0, 0, 0, 0, 0]` (id/name tokens, empty meshes, zeroed
///   flags/capabilities/value/stats, schema-default modifier_bits; triggers/sold_in omitted
///   as the kit entries omit them). Tokens come from
///   `kit-meta/core/items_atlas_tokens.txt` (ID_items order); the kit repeats 15 tokens
///   (tutorial set, voulge), and repeats are suffixed `_2` so seed ids stay unique while
///   every position holds. I1 judges the in-game meaning of the pilot zeros.
/// - **troops** (1072 positions, Tur9-T33): the same reference-fill, one table later in the
///   dependency order (items and factions are already filled, so a troop's `faction = 0`
///   and empty inventory resolve): `[token, token, token, 0, 0, 0, 0, [], 0, 0, 0, 0]` —
///   id/name/plural_name tokens, schema-default flags/scene, pilot-zero reserved/faction
///   (faction 0 is `fac_no_faction`, defined by the factions fill), empty inventory,
///   zeroed attributes/weapon_proficiencies/skills/face_code; the optional tail fields
///   are omitted as the kit's 12-field entries omit them. Tokens come from
///   `kit-meta/core/troops_atlas_tokens.txt` (ID_troops order, all unique today). I1
///   judges the in-game meaning of the pilot zeros (a level-0, attribute-0 troop).
/// - **parties** (240 positions, Tur10-T37) and **party_templates** (63 positions,
///   Tur10-T38): the same fill, next in dependency order (factions/items/troops already
///   filled, so their refs resolve) — parties
///   `[token, token, 0, 0, 0, 0, 0, 0, 0, (0, 0), []]` (id/name tokens, schema-default
///   menu/template/ai fields at their none value 0, pilot-zero flags/faction/personality,
///   `(0, 0)` coordinates, empty stacks; optional direction omitted), templates
///   `[token, token, 0, 0, 0, 0, []]` (same zeros, empty stacks). Tokens from
///   `kit-meta/core/parties_atlas_tokens.txt` /
///   `kit-meta/core/party_templates_atlas_tokens.txt` (all unique today). I1 judges.
/// - **menus** (217 positions, Tur12-Q2): `[token, 0, token, "none", [], []]` — id/text
///   tokens, pilot-zero packed flags, the kit's no-mesh `"none"`, empty operations/options.
///   Tokens from `kit-meta/core/menus_atlas_tokens.txt`. I1 judges (an empty start menu is
///   the known pilot risk).
/// - **mission_templates** (50 positions, Tur12-Q3): `[token, 0, 0, token, [], []]` —
///   id/description tokens, schema-default flags, pilot-zero mission_type (the kit's
///   `-1` "no type" is Native's; 0 is the pilot), empty spawn_records/triggers. Tokens
///   from `kit-meta/core/mission_templates_atlas_tokens.txt`. I1 judges.
/// - **scenes** (554 positions, Tur13-R1): `[token, 0, "none", "none", (0, 0), (0, 0), 0,
///   token, [], []]` — id/terrain tokens, schema-default flags, the kit's no-mesh/no-body
///   `"none"` (as in the kit entries), `(0, 0)` bounds, zero water, empty passages/chests;
///   optional outer-terrain tail omitted as most kit entries omit it. Tokens from
///   `kit-meta/core/scenes_atlas_tokens.txt`. I1 judges.
/// - **presentations** (49 positions, Tur13-R3): `[token, 0, 0, []]` — id token,
///   schema-default flags, pilot background mesh 0 (meshes[0], still Native-based today),
///   empty triggers. Tokens from `kit-meta/core/presentations_atlas_tokens.txt`. I1 judges.
/// - **animations** (670 positions, Tur16-V1; the old `fill = "kit"` exception retired):
///   `[token, 0, 0, [0, token, 0, 0, 0]]` — id token, pilot-zero packed flags/master flags,
///   one minimal 5-field sequence (the kit's `write_actions` indexes sequence fields 0..4,
///   so an empty sequence list is a kit IndexError — measured Tur16-V1). Animations are read
///   by index everywhere, so every position is filled (the anchor `stand` keeps place 0).
///   Tokens from `kit-meta/core/animations_atlas_tokens.txt`. I1 judges (a zero-length
///   pilot sequence means no motion until the modder defines real ones).
/// - **dialogs** (2.773 lines, Tur15-U1; design Tur13-R2/Tur14-S3): line-fill, not record
///   fill — each atlas line keeps its (partner flags, starting state, ending state) triple
///   from `kit-meta/core/dialogs_atlas_lines.txt` and pilots condition/text/consequence as
///   `([], "line_<pos>", [])`. The kit runtime's `extend` appends these unnamed lines
///   directly (their first field is an int, so there is no name to clash). I1 judges (pilot
///   lines always match their condition slot, so conversations follow Native's order with
///   token texts).
/// - **the remaining simple tables** (Tur14-S1, 2.287 positions): sounds `[token, 0, []]`,
///   meshes `[token, 0, token, 0, 0, 0, 0, 0, 0, 1, 1, 1]`, scene_props
///   `[token, 0, token, "0", []]`, map_icons `[token, 0, token, 1, 0, 0, 0, 0]`,
///   particle_systems `[token, 0, token, 0, 0, 0, 0, 0, 0, [0, 0]×10, [0, 0, 0], [0, 0, 0],
///   0, 0, 0]`, tableau_materials `[token, 0, token, 0, 0, 0, 0, 0, 0, []]`, music
///   `[token, "{token}.ogg", 0, 0]`, quests `[token, token, 0, token]`, info_pages
///   `[token, token, token]`, skins `[token, 0, token×4, []×7, token, 1, token, token, []]`,
///   postfx_params `[token, 0, 0, [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]]` (the kit indexes
///   four shader parameters per list — an empty list is a kit IndexError, measured Tur14-S1) —
///   id/name tokens, schema zeros/defaults,
///   empty lists, kit no-value markers where the kit has them. Tokens from
///   `kit-meta/core/<table>_atlas_tokens.txt` (all unique today). I1 judges each pilot.
///
/// The other tables' placeholders stay unseeded until their value tables are designed.
pub fn seed_records() -> Vec<crate::core_build_empty::SeedRecord> {
    fn py_text(s: &str) -> String {
        // The pilot values are plain ASCII without quotes or backslashes; keep the literal honest.
        debug_assert!(s.bytes().all(|b| b.is_ascii_graphic() || b == b' '));
        format!("\"{s}\"")
    }
    let mut out: Vec<crate::core_build_empty::SeedRecord> = placeholders_for_table("strings")
        .into_iter()
        .map(|p| {
            // The four hardwired texts exactly as Native writes them (strings.txt):
            // an empty text token-shifts the engine's strings parser into EOF at
            // startup ("Unexpected End of File ... strings.txt", owner CHECKUP I1
            // retest), and str_yes/str_no are the game's own prompt words.
            let text = match p.engine_id {
                "str_no_string" => "NO STRING!",
                "str_empty_string" => "_",
                "str_yes" => "Yes.",
                "str_no" => "No.",
                _ => "",
            };
            crate::core_build_empty::SeedRecord {
                table: "strings".to_owned(),
                id: p.engine_id.to_owned(),
                position: p.position,
                module: "module_strings".to_owned(),
                var: "strings".to_owned(),
                value: format!("[{}, {}]", py_text(p.uw_name), py_text(text)),
            }
        })
        .collect();
    for (position, &(token, name, flags, max_level, description)) in SKILL_KIT_ROWS.iter().enumerate() {
        out.push(crate::core_build_empty::SeedRecord {
            table: "skills".to_owned(),
            id: format!("skl_{token}"),
            position,
            module: "module_skills".to_owned(),
            var: "skills".to_owned(),
            value: format!(
                "[{}, {}, {}, {}, {}]",
                py_text(token),
                py_text(name),
                flags,
                max_level,
                py_text(description)
            ),
        });
    }
    for (position, token) in FACTION_TOKENS_BY_POSITION.iter().enumerate() {
        out.push(crate::core_build_empty::SeedRecord {
            table: "factions".to_owned(),
            id: format!("fac_{token}"),
            position,
            module: "module_factions".to_owned(),
            var: "factions".to_owned(),
            value: format!("[{}, {}, 0, 0, [], []]", py_text(token), py_text(token)),
        });
    }
    // Items reference-fill (Tur8-T29): every atlas position by token identity; a repeated
    // kit token (the tutorial set, voulge) takes a `_2` suffix so ids stay unique.
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for (position, raw_token) in items_atlas_tokens().iter().enumerate() {
        let occurrence = seen.entry(raw_token).or_insert(0);
        *occurrence += 1;
        let token = if *occurrence == 1 {
            (*raw_token).to_owned()
        } else {
            format!("{raw_token}_{occurrence}")
        };
        out.push(crate::core_build_empty::SeedRecord {
            table: "items".to_owned(),
            id: format!("itm_{token}"),
            position,
            module: "module_items".to_owned(),
            var: "items".to_owned(),
            value: format!("[{}, {}, [], 0, 0, 0, 0, 0]", py_text(&token), py_text(&token)),
        });
    }
    // Troops reference-fill (Tur9-T33): every atlas position by token identity.
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for (position, raw_token) in troops_atlas_tokens().iter().enumerate() {
        let occurrence = seen.entry(raw_token).or_insert(0);
        *occurrence += 1;
        let token = if *occurrence == 1 {
            (*raw_token).to_owned()
        } else {
            format!("{raw_token}_{occurrence}")
        };
        out.push(crate::core_build_empty::SeedRecord {
            table: "troops".to_owned(),
            id: format!("trp_{token}"),
            position,
            module: "module_troops".to_owned(),
            var: "troops".to_owned(),
            value: format!(
                "[{}, {}, {}, 0, 0, 0, 0, [], 0, 0, 0, 0]",
                py_text(&token),
                py_text(&token),
                py_text(&token)
            ),
        });
    }
    // Parties + party_templates reference-fill (Tur10-T37/T38): every atlas position by
    // token identity (the shared seen-suffix loop keeps ids unique if the kit ever repeats).
    fn push_token_seeds(
        out: &mut Vec<crate::core_build_empty::SeedRecord>,
        table: &str,
        var: &str,
        prefix: &str,
        module: &str,
        tokens: &[&str],
        value_of: &dyn Fn(&str) -> String,
    ) {
        let mut seen: HashMap<&str, usize> = HashMap::new();
        for (position, raw_token) in tokens.iter().enumerate() {
            let occurrence = seen.entry(raw_token).or_insert(0);
            *occurrence += 1;
            let token = if *occurrence == 1 {
                (*raw_token).to_owned()
            } else {
                format!("{raw_token}_{occurrence}")
            };
            out.push(crate::core_build_empty::SeedRecord {
                table: table.to_owned(),
                id: format!("{prefix}{token}"),
                position,
                module: module.to_owned(),
                var: var.to_owned(),
                value: value_of(&token),
            });
        }
    }
    // Paired variant for tables whose seed record carries a second field that is NOT the
    // record id (mesh/resource/filename/type references): tokens arrive as
    // (name, second) pairs from `paired_tokens`. Identity-seeding those fields wrote the
    // record id as its own resource name -- the empty-base boot failure
    // `get_object failed for mesh: main_menu_background` (real resource: main_menu_nord).
    fn push_paired_token_seeds(
        out: &mut Vec<crate::core_build_empty::SeedRecord>,
        table: &str,
        var: &str,
        prefix: &str,
        module: &str,
        pairs: &[(&'static str, &'static str)],
        value_of: &dyn Fn(&str, &str) -> String,
    ) {
        let mut seen: HashMap<&str, usize> = HashMap::new();
        for (position, &(raw_token, second)) in pairs.iter().enumerate() {
            let occurrence = seen.entry(raw_token).or_insert(0);
            *occurrence += 1;
            let token = if *occurrence == 1 {
                raw_token.to_owned()
            } else {
                format!("{raw_token}_{occurrence}")
            };
            out.push(crate::core_build_empty::SeedRecord {
                table: table.to_owned(),
                id: format!("{prefix}{token}"),
                position,
                module: module.to_owned(),
                var: var.to_owned(),
                value: value_of(&token, second),
            });
        }
    }
    push_token_seeds(&mut out, "parties", "parties", "p_", "module_parties", &parties_atlas_tokens(), &|t| {
        format!("[{}, {}, 0, 0, 0, 0, 0, 0, 0, (0, 0), []]", py_text(t), py_text(t))
    });
    push_token_seeds(
        &mut out,
        "party_templates",
        "party_templates",
        "pt_",
        "module_party_templates",
        &party_templates_atlas_tokens(),
        &|t| format!("[{}, {}, 0, 0, 0, 0, []]", py_text(t), py_text(t)),
    );
    push_token_seeds(&mut out, "menus", "game_menus", "menu_", "module_game_menus", &menus_atlas_tokens(), &|t| {
        format!("[{}, 0, {}, \"none\", [], []]", py_text(t), py_text(t))
    });
    push_paired_token_seeds(
        &mut out,
        "mission_templates",
        "mission_templates",
        "mst_",
        "module_mission_templates",
        &paired_tokens(MISSION_TEMPLATES_ATLAS_TOKENS),
        &|t, mission_type| {
            let mission_type: i64 = mission_type.parse().unwrap_or(-1);
            format!("[{}, 0, {}, {}, [], []]", py_text(t), mission_type, py_text(t))
        },
    );
    push_token_seeds(&mut out, "scenes", "scenes", "scn_", "module_scenes", &scenes_atlas_tokens(), &|t| {
        format!("[{}, 0, \"none\", \"none\", (0, 0), (0, 0), 0, {}, [], []]", py_text(t), py_text(t))
    });
    push_token_seeds(
        &mut out,
        "presentations",
        "presentations",
        "prsnt_",
        "module_presentations",
        &presentations_atlas_tokens(),
        &|t| format!("[{}, 0, 0, []]", py_text(t)),
    );
    // Remaining simple tables (Tur14-S1): same token fill, pilot per schema (see module doc).
    push_paired_token_seeds(
        &mut out,
        "sounds",
        "sounds",
        "snd_",
        "module_sounds",
        &paired_tokens(SOUNDS_TOKENS),
        &|t, files| {
            let files: Vec<String> = files
                .split(',')
                .map(str::trim)
                .filter(|f| !f.is_empty())
                .map(py_text)
                .collect();
            format!("[{}, 0, [{}]]", py_text(t), files.join(", "))
        },
    );
    push_paired_token_seeds(
        &mut out,
        "meshes",
        "meshes",
        "mesh_",
        "module_meshes",
        &paired_tokens(MESHES_TOKENS),
        &|t, resource| format!("[{}, 0, {}, 0, 0, 0, 0, 0, 0, 1, 1, 1]", py_text(t), py_text(resource)),
    );
    push_paired_token_seeds(
        &mut out,
        "scene_props",
        "scene_props",
        "spr_",
        "module_scene_props",
        &paired_tokens(SCENE_PROPS_TOKENS),
        &|t, mesh| format!("[{}, 0, {}, \"0\", []]", py_text(t), py_text(mesh)),
    );
    push_paired_token_seeds(
        &mut out,
        "map_icons",
        "map_icons",
        "icon_",
        "module_map_icons",
        &paired_tokens(MAP_ICONS_TOKENS),
        &|t, mesh| format!("[{}, 0, {}, 1, 0, 0, 0, 0]", py_text(t), py_text(mesh)),
    );
    push_paired_token_seeds(
        &mut out,
        "particle_systems",
        "particle_systems",
        "psys_",
        "module_particle_systems",
        &paired_tokens(PARTICLE_SYSTEMS_TOKENS),
        &|t, mesh| {
            format!(
                "[{}, 0, {}, 0, 0, 0, 0, 0, 0, {}, [0, 0], [0, 0], [0, 0, 0], [0, 0, 0], 0, 0, 0]",
                py_text(t),
                py_text(mesh),
                "[0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0]"
            )
        },
    );
    push_paired_token_seeds(
        &mut out,
        "tableau_materials",
        "tableaus",
        "tableau_",
        "module_tableau_materials",
        &paired_tokens(TABLEAU_MATERIALS_TOKENS),
        &|t, mesh| format!("[{}, 0, {}, 0, 0, 0, 0, 0, 0, []]", py_text(t), py_text(mesh)),
    );
    push_paired_token_seeds(
        &mut out,
        "music",
        "tracks",
        "track_",
        "module_music",
        &paired_tokens(MUSIC_TOKENS),
        &|t, file| format!("[{}, {}, 0, 0]", py_text(t), py_text(file)),
    );
    push_token_seeds(&mut out, "quests", "quests", "qst_", "module_quests", &atlas_tokens(QUESTS_TOKENS), &|t| {
        format!("[{}, {}, 0, {}]", py_text(t), py_text(t), py_text(t))
    });
    push_token_seeds(
        &mut out,
        "info_pages",
        "info_pages",
        "ip_",
        "module_info_pages",
        &atlas_tokens(INFO_PAGES_TOKENS),
        &|t| format!("[{}, {}, {}]", py_text(t), py_text(t), py_text(t)),
    );
    // Skins are not seeded (Tur27, CHECKUP I1 in-game finding): the token pilot wrote
    // the skin's own id (`man`) into every mesh field, and the engine failed at
    // startup with "Unable to find mesh: man". The two hardwired skins stay Native —
    // the same grounds as simple_triggers/triggers: engine data, not reference fill.
    // The table's `new` coverage cell therefore stays empty.
    push_token_seeds(
        &mut out,
        "postfx_params",
        "postfx_params",
        "pfx_",
        "module_postfx",
        &atlas_tokens(POSTFX_PARAMS_TOKENS),
        &|t| format!("[{}, 0, 0, [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]]", py_text(t)),
    );
    // Dialogs line-fill (Tur15-U1): each atlas line keeps its (partner, start, end) triple;
    // condition/text/consequence pilot as ([], "line_<pos>", []). The runtime's extend
    // appends these unnamed lines directly (first field is an int).
    for (position, (partner, start, end)) in dialogs_atlas_lines().iter().enumerate() {
        out.push(crate::core_build_empty::SeedRecord {
            table: "dialogs".to_owned(),
            id: format!("line_{position}"),
            position,
            module: "module_dialogs".to_owned(),
            var: "dialogs".to_owned(),
            value: format!(
                "({partner}, {}, [], \"line_{position}\", {}, [])",
                py_text(start),
                py_text(end)
            ),
        });
    }
    // Animations reference-fill (Tur16-V1): the fill="kit" exception retires with the pilots.
    push_token_seeds(
        &mut out,
        "animations",
        "animations",
        "anim_",
        "module_animations",
        &atlas_tokens(ANIMATIONS_TOKENS),
        &|t| format!("[{}, 0, 0, [0, {}, 0, 0, 0]]", py_text(t), py_text(t)),
    );
    out
}

/// Every faction position 0..=33 by its atlas name token (`ID_factions` order): the 3
/// hardwired factions at their kit places, the other 31 as fillers (Tur5-T19 wall, resolved
/// by Tur7-T25). Pinned against [`HARDWIRED_PLACEHOLDERS`] by the tests below.
const FACTION_TOKENS_BY_POSITION: &[&str] = &[
    "no_faction", "commoners", "outlaws", "neutral", "innocents", "merchants", "dark_knights",
    "culture_1", "culture_2", "culture_3", "culture_4", "culture_5", "culture_6", "player_faction",
    "player_supporters_faction", "kingdom_1", "kingdom_2", "kingdom_3", "kingdom_4", "kingdom_5",
    "kingdom_6", "kingdoms_end", "robber_knights", "khergits", "black_khergits", "manhunters",
    "deserters", "mountain_bandits", "forest_bandits", "undeads", "slavers", "peasant_rebels",
    "noble_refugees", "ccoop_all_stars",
];

/// The items reference-fill tokens (`kit-meta/core/items_atlas_tokens.txt`, ID_items order,
/// one per line, `#` comments skipped): parsed once per `seed_records()` call (620 lines).
const ITEMS_ATLAS_TOKENS: &str = include_str!("../../../kit-meta/core/items_atlas_tokens.txt");

fn items_atlas_tokens() -> Vec<&'static str> {
    ITEMS_ATLAS_TOKENS
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect()
}

/// The troops reference-fill tokens (`kit-meta/core/troops_atlas_tokens.txt`, ID_troops order).
const TROOPS_ATLAS_TOKENS: &str = include_str!("../../../kit-meta/core/troops_atlas_tokens.txt");

fn troops_atlas_tokens() -> Vec<&'static str> {
    TROOPS_ATLAS_TOKENS
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect()
}

/// The parties reference-fill tokens (`kit-meta/core/parties_atlas_tokens.txt`, ID_parties order).
const PARTIES_ATLAS_TOKENS: &str = include_str!("../../../kit-meta/core/parties_atlas_tokens.txt");

fn parties_atlas_tokens() -> Vec<&'static str> {
    PARTIES_ATLAS_TOKENS
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect()
}

/// The party-template reference-fill tokens (`kit-meta/core/party_templates_atlas_tokens.txt`).
const PARTY_TEMPLATES_ATLAS_TOKENS: &str =
    include_str!("../../../kit-meta/core/party_templates_atlas_tokens.txt");

fn party_templates_atlas_tokens() -> Vec<&'static str> {
    PARTY_TEMPLATES_ATLAS_TOKENS
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect()
}

/// The menus reference-fill tokens (`kit-meta/core/menus_atlas_tokens.txt`, ID_menus order).
const MENUS_ATLAS_TOKENS: &str = include_str!("../../../kit-meta/core/menus_atlas_tokens.txt");

fn menus_atlas_tokens() -> Vec<&'static str> {
    MENUS_ATLAS_TOKENS
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect()
}

/// The mission-template reference-fill tokens (`kit-meta/core/mission_templates_atlas_tokens.txt`).
const MISSION_TEMPLATES_ATLAS_TOKENS: &str =
    include_str!("../../../kit-meta/core/mission_templates_atlas_tokens.txt");

/// The scenes reference-fill tokens (`kit-meta/core/scenes_atlas_tokens.txt`, ID_scenes order).
const SCENES_ATLAS_TOKENS: &str = include_str!("../../../kit-meta/core/scenes_atlas_tokens.txt");

fn scenes_atlas_tokens() -> Vec<&'static str> {
    SCENES_ATLAS_TOKENS
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect()
}

/// The presentations reference-fill tokens (`kit-meta/core/presentations_atlas_tokens.txt`).
const PRESENTATIONS_ATLAS_TOKENS: &str =
    include_str!("../../../kit-meta/core/presentations_atlas_tokens.txt");

fn presentations_atlas_tokens() -> Vec<&'static str> {
    PRESENTATIONS_ATLAS_TOKENS
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect()
}

/// One token per line from a `kit-meta/core/<table>_atlas_tokens.txt` text (`#` skipped).
fn atlas_tokens(text: &'static str) -> Vec<&'static str> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect()
}

/// `(name, second)` pairs from a paired token text (`kit-meta/core/*_atlas_tokens.txt`
/// regenerated by `py/refresh_seed_tokens.py`): the second field is the kit record's
/// own reference value (mesh/resource/filename/mission-type), copied verbatim from the
/// atlas dump. A line without a tab falls back to identity (second == name), which is
/// only correct where the kit record itself is identity.
fn paired_tokens(text: &'static str) -> Vec<(&'static str, &'static str)> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| match line.split_once('\t') {
            Some((name, second)) => (name.trim(), second.trim()),
            None => (line, line),
        })
        .collect()
}

const SOUNDS_TOKENS: &str = include_str!("../../../kit-meta/core/sounds_atlas_tokens.txt");
const MESHES_TOKENS: &str = include_str!("../../../kit-meta/core/meshes_atlas_tokens.txt");
const SCENE_PROPS_TOKENS: &str = include_str!("../../../kit-meta/core/scene_props_atlas_tokens.txt");
const MAP_ICONS_TOKENS: &str = include_str!("../../../kit-meta/core/map_icons_atlas_tokens.txt");
const PARTICLE_SYSTEMS_TOKENS: &str =
    include_str!("../../../kit-meta/core/particle_systems_atlas_tokens.txt");
const TABLEAU_MATERIALS_TOKENS: &str =
    include_str!("../../../kit-meta/core/tableau_materials_atlas_tokens.txt");
const MUSIC_TOKENS: &str = include_str!("../../../kit-meta/core/music_atlas_tokens.txt");
const QUESTS_TOKENS: &str = include_str!("../../../kit-meta/core/quests_atlas_tokens.txt");
const INFO_PAGES_TOKENS: &str = include_str!("../../../kit-meta/core/info_pages_atlas_tokens.txt");

const POSTFX_PARAMS_TOKENS: &str = include_str!("../../../kit-meta/core/postfx_params_atlas_tokens.txt");
const ANIMATIONS_TOKENS: &str = include_str!("../../../kit-meta/core/animations_atlas_tokens.txt");

/// The dialogs line-fill triples (`kit-meta/core/dialogs_atlas_lines.txt`):
/// `<partner_flags>\t<starting_state>\t<ending_state>` per line, comments skipped.
const DIALOGS_ATLAS_LINES: &str = include_str!("../../../kit-meta/core/dialogs_atlas_lines.txt");

fn dialogs_atlas_lines() -> Vec<(i64, &'static str, &'static str)> {
    DIALOGS_ATLAS_LINES
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let mut parts = line.split('\t');
            let partner: i64 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
            let start = parts.next().unwrap_or("");
            let end = parts.next().unwrap_or("");
            (partner, start, end)
        })
        .collect()
}

/// The kit's 42 skill rows in `ID_skills` order (position 0..=41): `(token, display name,
/// skill_flags, maximum_level, description)` copied from `Module_system 1.171/module_skills.py:41-84`
/// (the 22 hardwired skills at their kit places, the reserved/persuasion/looting fillers between).
/// `process_skills.py:19-20` writes `skl_<token> <name> <flags> <maximum_level> <description>`
/// (spaces -> `_`); the description must be non-empty or the fifth field disappears from
/// skills.txt and the engine's whitespace parse shifts into the next record. The 2026-12-13 boot
/// audit fixed the count to 42 (positions 37..=41 were missing); the 2026-12-18 owner hit the
/// remaining empty-description error at New Game. Pinned against [`HARDWIRED_PLACEHOLDERS`] by
/// the tests below.
const SKILL_KIT_ROWS: [(&str, &str, u32, u32, &str); 42] = [
    ("trade", "Trade", 19, 10, "Every level of this skill reduces your trade penalty by 5%%. (Party skill)"),
    ("leadership", "Leadership", 3, 10, "Every point increases maximum number of troops you can command by 5, increases your party morale and reduces troop wages by 5%%. (Leader skill)"),
    ("prisoner_management", "Prisoner Management", 3, 10, "Every level of this skill increases maximum number of prisoners by %d. (Leader skill)"),
    ("reserved_1", "Reserved Skill 1", 259, 10, "This is a reserved skill."),
    ("reserved_2", "Reserved Skill 2", 259, 10, "This is a reserved skill."),
    ("reserved_3", "Reserved Skill 3", 259, 10, "This is a reserved skill."),
    ("reserved_4", "Reserved Skill 4", 259, 10, "This is a reserved skill."),
    ("persuasion", "Persuasion", 2, 10, "This skill helps you make other people accept your point of view. It also lowers the minimum level of relationship needed to get NPCs to do what you want. (Personal skill)"),
    ("engineer", "Engineer", 18, 10, "This skill allows you to construct siege equipment and fief improvements more efficiently. (Party skill)"),
    ("first_aid", "First Aid", 18, 10, "Heroes regain 5%% per skill level of hit-points lost during mission. (Party skill)"),
    ("surgery", "Surgery", 18, 10, "Each point to this skill gives a 4%% chance that a mortally struck party member will be wounded rather than killed. (Party skill)"),
    ("wound_treatment", "Wound Treatment", 18, 10, "Party healing speed is increased by 20%% per level of this skill. (Party skill)"),
    ("inventory_management", "Inventory Management", 2, 10, "Increases inventory capacity by +6 per skill level. (Leader skill)"),
    ("spotting", "Spotting", 18, 10, "Party seeing range is increased by 10%% per skill level. (Party skill)"),
    ("pathfinding", "Path-finding", 18, 10, "Party map speed is increased by 3%% per skill level. (Party skill)"),
    ("tactics", "Tactics", 18, 10, "Every two levels of this skill increases starting battle advantage by 1. (Party skill)"),
    ("tracking", "Tracking", 18, 10, "Tracks become more informative. (Party skill)"),
    ("trainer", "Trainer", 2, 10, "Every day, each hero with this skill adds some experience to every other member of the party whose level is lower than his/hers. Experience gained goes as: {0,4,10,16,23,30,38,46,55,65,80}. (Personal skill)"),
    ("reserved_5", "Reserved Skill 5", 258, 10, "This is a reserved skill."),
    ("reserved_6", "Reserved Skill 6", 258, 10, "This is a reserved skill."),
    ("reserved_7", "Reserved Skill 7", 258, 10, "This is a reserved skill."),
    ("reserved_8", "Reserved Skill 8", 258, 10, "This is a reserved skill."),
    ("looting", "Looting", 17, 10, "This skill increases the amount of loot obtained by 10%% per skill level. (Party skill)"),
    ("horse_archery", "Horse Archery", 1, 10, "Reduces damage and accuracy penalties for archery and throwing from horseback. (Personal skill)"),
    ("riding", "Riding", 1, 10, "Enables you to ride horses of higher difficulty levels and increases your riding speed and manuever. (Personal skill)"),
    ("athletics", "Athletics", 1, 10, "Improves your running speed. (Personal skill)"),
    ("shield", "Shield", 1, 10, "Reduces damage to shields (by 8%% per skill level) and improves shield speed and coverage. (Personal skill)"),
    ("weapon_master", "Weapon Master", 1, 10, "Makes it easier to learn weapon proficiencies and increases the proficiency limits. Limits go as: 60, 100, 140, 180, 220, 260, 300, 340, 380, 420. (Personal skill)"),
    ("reserved_9", "Reserved Skill 9", 257, 10, "This is a reserved skill."),
    ("reserved_10", "Reserved Skill 10", 257, 10, "This is a reserved skill."),
    ("reserved_11", "Reserved Skill 11", 257, 10, "This is a reserved skill."),
    ("reserved_12", "Reserved Skill 12", 257, 10, "This is a reserved skill."),
    ("reserved_13", "Reserved Skill 13", 257, 10, "This is a reserved skill."),
    ("power_draw", "Power Draw", 0, 10, "Lets character use more powerful bows. Each point to this skill (up to four plus power-draw requirement of the bow) increases bow damage by 14%%. (Personal skill)"),
    ("power_throw", "Power Throw", 0, 10, "Each point to this skill increases throwing damage by 10%%. (Personal skill)"),
    ("power_strike", "Power Strike", 0, 10, "Each point to this skill increases melee damage by 8%%. (Personal skill)"),
    ("ironflesh", "Ironflesh", 0, 10, "Each point to this skill increases hit points by +2. (Personal skill)"),
    ("reserved_14", "Reserved Skill 14", 256, 10, "This is a reserved skill."),
    ("reserved_15", "Reserved Skill 15", 256, 10, "This is a reserved skill."),
    ("reserved_16", "Reserved Skill 16", 256, 10, "This is a reserved skill."),
    ("reserved_17", "Reserved Skill 17", 256, 10, "This is a reserved skill."),
    ("reserved_18", "Reserved Skill 18", 256, 10, "This is a reserved skill."),
];

/// The record schema of a placeholder table, embedded from `kit-meta/records/<table>.toml`
/// (the same files `embedded_meta` embeds for the record layer). Parsed once.
#[cfg(test)]
pub fn placeholder_schema(table: &str) -> Option<&'static RecordSchema> {
    static SCHEMAS: OnceLock<HashMap<&'static str, RecordSchema>> = OnceLock::new();
    let schemas = SCHEMAS.get_or_init(|| {
        const TEXTS: &[(&str, &str)] = &[
            ("troops", include_str!("../../../kit-meta/records/troops.toml")),
            ("items", include_str!("../../../kit-meta/records/items.toml")),
            ("factions", include_str!("../../../kit-meta/records/factions.toml")),
            ("parties", include_str!("../../../kit-meta/records/parties.toml")),
            ("party_templates", include_str!("../../../kit-meta/records/party_templates.toml")),
            ("strings", include_str!("../../../kit-meta/records/strings.toml")),
            ("mission_templates", include_str!("../../../kit-meta/records/mission_templates.toml")),
            ("skills", include_str!("../../../kit-meta/records/skills.toml")),
            ("menus", include_str!("../../../kit-meta/records/menus.toml")),
        ];
        TEXTS
            .iter()
            .map(|(table, text)| {
                let schema = RecordSchema::from_toml_str(text)
                    .unwrap_or_else(|e| panic!("embedded schema for {table}: {e}"));
                (*table, schema)
            })
            .collect()
    });
    schemas.get(table)
}

/// What a placeholder record may carry, and what it may not: `defaults` are the schema's own
/// `default` values in field order; `required_fields` are the schema fields with no default and
/// no `optional` marker. Nothing else is invented — a field the schema does not default is the
/// integrator's (or the user's) to supply, loudly, per ROADMAP risk (4).
#[cfg(test)]
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceholderPlan {
    pub defaults: Vec<(String, serde_json::Value)>,
    pub required_fields: Vec<String>,
}

/// The plan for one placeholder, from its table's schema.
#[cfg(test)]
pub fn placeholder_plan(placeholder: &HardwiredPlaceholder) -> PlaceholderPlan {
    match placeholder_schema(placeholder.table) {
        Some(schema) => PlaceholderPlan {
            defaults: schema
                .fields
                .iter()
                .filter_map(|f| f.default.as_ref().map(|v| (f.name.clone(), v.clone())))
                .collect(),
            required_fields: schema.fields.iter().filter(|f| f.is_required()).map(|f| f.name.clone()).collect(),
        },
        None => PlaceholderPlan { defaults: Vec::new(), required_fields: Vec::new() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    const HARDWIRED_TOML: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../kit-meta/hardwired.toml");

    /// One `[[record]]` block read back from `hardwired.toml` by a line parser (test-only: the
    /// file's shape is fixed, and only the keys the module mirrors are read).
    #[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
    struct TomlRecord {
        table: String,
        id: String,
        position: usize,
        evidence: String,
        certainty: String,
    }

    fn toml_string(line: &str) -> String {
        let start = line.find('"').expect("quoted toml value");
        let rest = &line[start + 1..];
        let end = rest.find('"').expect("closing quote");
        rest[..end].to_owned()
    }

    /// `(records, dialog_state_names, has_animations_fill_kit)` from the file on disk.
    fn read_hardwired_toml() -> (Vec<TomlRecord>, Vec<String>, bool) {
        let text = std::fs::read_to_string(HARDWIRED_TOML)
            .unwrap_or_else(|e| panic!("{HARDWIRED_TOML}: {e}"));
        let mut records = Vec::new();
        let mut dialog_names = Vec::new();
        let mut fill_kit = false;
        let mut block: Option<&'static str> = None;
        let (mut table, mut id, mut evidence, mut certainty, mut name) =
            (String::new(), String::new(), String::new(), String::new(), String::new());
        let mut position = 0usize;
        for raw in text.lines() {
            let line = raw.trim();
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            if line == "[[record]]" || line == "[[dialog_state]]" || line == "[[table_rule]]" {
                if block == Some("record") {
                    records.push(TomlRecord {
                        table: table.clone(),
                        id: id.clone(),
                        position,
                        evidence: evidence.clone(),
                        certainty: certainty.clone(),
                    });
                }
                if block == Some("dialog_state") {
                    dialog_names.push(name.clone());
                }
                block = Some(match line {
                    "[[record]]" => "record",
                    "[[dialog_state]]" => "dialog_state",
                    _ => "table_rule",
                });
                (table.clear(), id.clear(), evidence.clear(), certainty.clear(), name.clear());
                position = 0;
                continue;
            }
            if block == Some("table_rule") && line.starts_with("fill") && toml_string(line) == "kit" {
                fill_kit = true;
            }
            let Some((key, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            match key.trim() {
                "table" if block == Some("record") || block == Some("table_rule") => table = toml_string(line),
                "id" if block == Some("record") => id = toml_string(line),
                "evidence" if block == Some("record") => evidence = toml_string(line),
                "certainty" if block == Some("record") => certainty = toml_string(line),
                "name" if block == Some("dialog_state") => name = toml_string(line),
                "position" => position = value.parse().expect("position is an integer"),
                _ => {}
            }
        }
        if block == Some("record") {
            records.push(TomlRecord { table, id, position, evidence, certainty });
        }
        if block == Some("dialog_state") {
            dialog_names.push(name);
        }
        (records, dialog_names, fill_kit)
    }

    fn schema_on_disk(table: &str) -> RecordSchema {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../kit-meta/records/")
            .to_owned()
            + table
            + ".toml";
        RecordSchema::from_path(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
    }

    #[test]
    fn sixty_one_placeholders_match_hardwired_toml() {
        let (records, _, _) = read_hardwired_toml();
        assert_eq!(records.len(), 62, "hardwired.toml [[record]] count (61 placeholders + animations anchor)");
        let animations: Vec<&TomlRecord> = records.iter().filter(|r| r.table == "animations").collect();
        assert_eq!(animations.len(), 1, "exactly one animations anchor record");
        assert_eq!(animations[0].id, ANIMATIONS_ANCHOR_ENGINE_ID);
        assert_eq!(animations[0].position, 0);
        assert!(!placeholders().iter().any(|p| p.table == "animations"), "animations must not be placeholders");

        let want: BTreeSet<(String, String, usize, String, String)> = records
            .iter()
            .filter(|r| r.table != "animations")
            .map(|r| (r.table.clone(), r.id.clone(), r.position, r.evidence.clone(), r.certainty.clone()))
            .collect();
        let got: BTreeSet<(String, String, usize, String, String)> = placeholders()
            .iter()
            .map(|p| (p.table.to_owned(), p.engine_id.to_owned(), p.position, p.evidence.to_owned(), p.certainty.to_owned()))
            .collect();
        assert_eq!(got, want, "placeholder identities drifted from kit-meta/hardwired.toml");
        assert_eq!(placeholders().len(), HARDWIRED_PLACEHOLDER_COUNT);
        assert_eq!(HARDWIRED_PLACEHOLDER_COUNT, 61);
    }

    #[test]
    fn per_table_counts_positions_and_gaps() {
        let want_counts: BTreeMap<&str, usize> = [
            ("troops", 4),
            ("items", 17),
            ("factions", 3),
            ("parties", 3),
            ("party_templates", 4),
            ("strings", 4),
            ("mission_templates", 2),
            ("skills", 22),
            ("menus", 2),
        ]
        .into_iter()
        .collect();
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        let mut seen_positions: BTreeSet<(&str, usize)> = BTreeSet::new();
        let mut seen_ids: BTreeSet<(&str, &str)> = BTreeSet::new();
        for p in placeholders() {
            *counts.entry(p.table).or_default() += 1;
            assert!(seen_positions.insert((p.table, p.position)), "{} position {} twice", p.table, p.position);
            assert!(seen_ids.insert((p.table, p.engine_id)), "{} twice", p.engine_id);
            assert!(!p.evidence.is_empty() && p.evidence.contains(':'), "{}: evidence {:?}", p.engine_id, p.evidence);
            assert!(matches!(p.certainty, "comment" | "inferred"), "{}: certainty {:?}", p.engine_id, p.certainty);
        }
        assert_eq!(counts, want_counts);
        assert_eq!(
            counts.keys().copied().collect::<BTreeSet<_>>(),
            HARDWIRED_TABLES.iter().copied().collect::<BTreeSet<_>>()
        );

        // Skills keep the kit's numbering, gaps and all (reserved 3-7, 18-22, 28-32 unnamed here).
        let skill_positions: Vec<usize> = placeholders_for_table("skills").iter().map(|p| p.position).collect();
        assert_eq!(
            skill_positions,
            vec![0, 1, 2, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 23, 24, 25, 26, 27, 33, 34, 35, 36]
        );
        // Every other table is a contiguous head of its table.
        for table in ["troops", "items", "factions", "parties", "party_templates", "strings", "mission_templates", "menus"] {
            let positions: Vec<usize> = placeholders_for_table(table).iter().map(|p| p.position).collect();
            assert_eq!(positions, (0..positions.len()).collect::<Vec<_>>(), "{table} positions");
        }
        // Exactly one inferred record: the post-character-creation menu.
        let inferred: Vec<&HardwiredPlaceholder> =
            placeholders().iter().filter(|p| p.certainty == "inferred").collect();
        assert_eq!(inferred.len(), 1);
        assert_eq!(inferred[0].engine_id, "menu_start_phase_2");
    }

    #[test]
    fn uw_names_are_engine_ids_without_the_schema_prefix() {
        for table in HARDWIRED_TABLES {
            let schema = schema_on_disk(table);
            for p in placeholders_for_table(table) {
                assert_eq!(p.kind, schema.kind, "{} kind", p.engine_id);
                let stripped = p
                    .engine_id
                    .strip_prefix(schema.id_prefix.as_str())
                    .unwrap_or_else(|| panic!("{} lacks schema prefix {:?}", p.engine_id, schema.id_prefix));
                assert_eq!(stripped, p.uw_name, "{} uw_name", p.engine_id);
            }
        }
        // The two the ROADMAP golden cases name.
        assert_eq!(placeholder_by_uw_name("troops", "player").unwrap().engine_id, "trp_player");
        assert_eq!(placeholder_by_uw_name("parties", "main_party").unwrap().engine_id, "p_main_party");
        assert_eq!(placeholder_by_engine_id("trp_player").unwrap().position, 0);
        assert_eq!(placeholder_by_position("menus", 1).unwrap().uw_name, "start_phase_2");
        assert!(is_hardwired("troops", "trp_player"));
        assert!(!is_hardwired("troops", "trp_player_mara"));
        assert!(!is_hardwired("skills", "skl_persuasion"), "persuasion is not in the kit's hardcoded list");
    }

    #[test]
    fn defaults_are_schema_defaults_and_required_the_rest() {
        for table in HARDWIRED_TABLES {
            let schema = schema_on_disk(table);
            let want_defaults: Vec<(String, serde_json::Value)> = schema
                .fields
                .iter()
                .filter_map(|f| f.default.as_ref().map(|v| (f.name.clone(), v.clone())))
                .collect();
            let want_required: Vec<String> =
                schema.fields.iter().filter(|f| f.is_required()).map(|f| f.name.clone()).collect();
            for p in placeholders_for_table(table) {
                let plan = placeholder_plan(p);
                assert_eq!(plan.defaults, want_defaults, "{} defaults", p.engine_id);
                assert_eq!(plan.required_fields, want_required, "{} required fields", p.engine_id);
            }
        }
        let troop = placeholder_by_engine_id("trp_player").unwrap();
        assert_eq!(
            placeholder_plan(troop).defaults,
            vec![
                ("troop_flags".to_owned(), serde_json::json!(0)),
                ("scene".to_owned(), serde_json::json!(0)),
                ("inventory".to_owned(), serde_json::json!([])),
                ("upgrade_1".to_owned(), serde_json::json!(0)),
                ("upgrade_2".to_owned(), serde_json::json!(0)),
            ]
        );
        // Tables whose schema states no defaults: the plan honestly reports every field required.
        // (Factions is not one any more: `relations` carries the derivable empty-list default,
        // covered by the dynamic comparison above.)
        for (id, first_required) in [("str_no_string", "field_1"), ("menu_start_game_0", "id")] {
            let plan = placeholder_plan(placeholder_by_engine_id(id).unwrap());
            assert!(plan.defaults.is_empty(), "{id} defaults");
            assert_eq!(plan.required_fields.first().map(String::as_str), Some(first_required), "{id} required");
        }
        // The schema `id` field (where the schema has one) is required and identity-filled by
        // the integrator from engine_id — never invented here.
        let skill = placeholder_by_engine_id("skl_trade").unwrap();
        assert!(placeholder_plan(skill).required_fields.iter().any(|f| f == "id"));
    }

    #[test]
    fn user_definition_replaces_its_placeholder() {
        assert_eq!(effective_placeholders(&[]).len(), 61);
        // UW spelling replaces; engine-id spelling replaces; another table does not.
        let kept = effective_placeholders(&[("troops", "player"), ("parties", "p_main_party"), ("items", "player")]);
        assert_eq!(kept.len(), 59);
        assert!(!kept.iter().any(|p| p.engine_id == "trp_player"));
        assert!(!kept.iter().any(|p| p.engine_id == "p_main_party"));
        assert!(kept.iter().any(|p| p.engine_id == "trp_temp_troop"), "neighbours stay");
        // Order is the generation order with the two removed.
        let positions: Vec<(&str, usize)> = kept.iter().map(|p| (p.engine_id, p.position)).collect();
        assert_eq!(positions[0], ("trp_multiplayer_profile_troop_male", 1));
        assert!(user_replaces(placeholder_by_engine_id("trp_player").unwrap(), "troops", "player"));
        assert!(!user_replaces(placeholder_by_engine_id("trp_player").unwrap(), "parties", "player"));
    }

    #[test]
    fn pilot_seeds_are_the_four_strings_in_position_order() {
        let seeds = seed_records();
        let strings: Vec<&crate::core_build_empty::SeedRecord> =
            seeds.iter().filter(|s| s.table == "strings").collect();
        assert_eq!(strings.len(), 4);
        let shape: Vec<(&str, usize, &str)> = strings.iter().map(|s| (s.id.as_str(), s.position, s.value.as_str())).collect();
        assert_eq!(
            shape,
            [
                ("str_no_string", 0, "[\"no_string\", \"NO STRING!\"]"),
                ("str_empty_string", 1, "[\"empty_string\", \"_\"]"),
                ("str_yes", 2, "[\"yes\", \"Yes.\"]"),
                ("str_no", 3, "[\"no\", \"No.\"]"),
            ]
        );
        assert!(strings.iter().all(|s| s.module == "module_strings" && s.var == "strings"));
    }

    #[test]
    fn skill_seeds_fill_every_position_with_the_kit_tokens() {
        let seeds = seed_records();
        let skills: Vec<&crate::core_build_empty::SeedRecord> =
            seeds.iter().filter(|s| s.table == "skills").collect();
        assert_eq!(skills.len(), 42, "positions 0..=41, gaps filled");
        for (position, seed) in skills.iter().enumerate() {
            assert_eq!(seed.position, position);
            assert_eq!(seed.module, "module_skills");
            assert_eq!(seed.var, "skills");
        }
        // Every position carries the kit's own row: name, flags, max level and a non-empty
        // description (process_skills.py writes five whitespace fields; an empty description
        // drops the fifth and shifts the engine's reader into the next skill).
        for (position, (token, name, flags, max_level, description)) in SKILL_KIT_ROWS.iter().enumerate() {
            let seed = &skills[position];
            assert_eq!(seed.id, format!("skl_{token}"));
            assert_eq!(seed.value, format!("[\"{token}\", \"{name}\", {flags}, {max_level}, \"{description}\"]"));
            assert!(!description.is_empty(), "position {position}: empty description");
            assert!(!name.is_empty(), "position {position}: empty name");
            assert!(!token.is_empty(), "position {position}: empty token");
            // The exact line process_skills.py:19-20 writes for skills.txt: five fields.
            let line = format!(
                "skl_{token} {} {flags} {max_level} {}",
                name.replace(' ', "_"),
                description.replace(' ', "_")
            );
            assert_eq!(line.split_whitespace().count(), 5, "position {position}: `{line}`");
        }
        // The kit's well-known rows (Native skills.txt) keep their values.
        assert_eq!(SKILL_KIT_ROWS[0], ("trade", "Trade", 19, 10, "Every level of this skill reduces your trade penalty by 5%%. (Party skill)"));
        assert_eq!(SKILL_KIT_ROWS[8], ("engineer", "Engineer", 18, 10, "This skill allows you to construct siege equipment and fief improvements more efficiently. (Party skill)"));
        // Named skills sit at their kit places.
        for p in placeholders_for_table("skills") {
            let seed = &skills[p.position];
            assert_eq!(seed.id, p.engine_id, "position {}", p.position);
        }
        // The fillers the kit list leaves unnamed are at their atlas places.
        assert_eq!(skills[3].id, "skl_reserved_1");
        assert_eq!(skills[7].id, "skl_persuasion");
        assert_eq!(skills[22].id, "skl_looting");
        assert_eq!(skills[36].id, "skl_ironflesh");
        assert_eq!(skills[41].id, "skl_reserved_18");
    }

    #[test]
    fn faction_seeds_fill_every_atlas_position_with_the_kit_tokens() {
        // Tur7-T25 (factions v2): all 34 atlas positions seeded by token identity, so the
        // still-Native items list's `fac_kingdom_*` references resolve (the T19 wall) and the
        // 3 hardwired factions keep their kit places. The smoke build proves the wiring.
        let seeds = seed_records();
        let factions: Vec<&crate::core_build_empty::SeedRecord> =
            seeds.iter().filter(|s| s.table == "factions").collect();
        assert_eq!(factions.len(), 34, "positions 0..=33, fillers included");
        for (position, seed) in factions.iter().enumerate() {
            assert_eq!(seed.position, position);
            assert_eq!(seed.module, "module_factions");
            assert_eq!(seed.var, "factions");
        }
        // The hardwired three sit at their kit places with token-identity values.
        for p in placeholders_for_table("factions") {
            let seed = &factions[p.position];
            assert_eq!(seed.id, p.engine_id, "position {}", p.position);
            assert_eq!(seed.value, format!("[\"{}\", \"{}\", 0, 0, [], []]", p.uw_name, p.uw_name));
        }
        // The fillers other tables reference are at their atlas places.
        assert_eq!(factions[13].id, "fac_player_faction");
        assert_eq!(factions[16].id, "fac_kingdom_2");
        assert_eq!(factions[20].id, "fac_kingdom_6");
        assert_eq!(factions[33].id, "fac_ccoop_all_stars");
    }

    #[test]
    fn item_seeds_fill_every_atlas_position_with_unique_token_ids() {
        // Tur8-T29 (reference-fill): all 620 atlas positions seeded by token identity, so the
        // still-Native tables' `itm_` references resolve. The kit repeats 15 tokens; repeats
        // carry a `_2` suffix (positions hold, ids stay unique — `patches()` refuses dup ids).
        let seeds = seed_records();
        let items: Vec<&crate::core_build_empty::SeedRecord> =
            seeds.iter().filter(|s| s.table == "items").collect();
        assert_eq!(items.len(), 620, "every ID_items position");
        let mut ids = std::collections::BTreeSet::new();
        for (position, seed) in items.iter().enumerate() {
            assert_eq!(seed.position, position);
            assert_eq!(seed.module, "module_items");
            assert_eq!(seed.var, "items");
            assert!(ids.insert(&seed.id), "duplicate seed id {}", seed.id);
        }
        // The 17 hardwired items sit at their kit places with token-identity values.
        for p in placeholders_for_table("items") {
            let seed = &items[p.position];
            assert_eq!(seed.id, p.engine_id, "position {}", p.position);
            assert_eq!(seed.value, format!("[\"{}\", \"{}\", [], 0, 0, 0, 0, 0]", p.uw_name, p.uw_name));
        }
        // Repeated kit tokens: first copy keeps the name, the repeat is suffixed.
        assert_eq!(items[13].id, "itm_tutorial_sword");
        assert_eq!(items[128].id, "itm_tutorial_sword_2");
        assert_eq!(items[398].id, "itm_voulge");
        assert_eq!(items[428].id, "itm_voulge_2");
        assert_eq!(items[619].id, "itm_ccoop_new_items_end");
    }

    #[test]
    fn without_removes_a_filler_seed_the_user_redefines() {
        // Tur8-T29 pin: `SeedPlan::without` drops filler seeds by (table, id), so a user's own
        // `new item horse_meat` (or a skills filler) replaces its pilot instead of clashing.
        let plan = crate::core_build_empty::SeedPlan { records: seed_records(), scripts: Vec::new() };
        let before = plan.records.len();
        let mut replaced = std::collections::BTreeSet::new();
        replaced.insert(("items".to_owned(), "itm_horse_meat".to_owned()));
        replaced.insert(("skills".to_owned(), "skl_reserved_1".to_owned()));
        let trimmed = plan.without(&replaced);
        assert_eq!(trimmed.records.len(), before - 2);
        assert!(trimmed.records.iter().all(|r| r.id != "itm_horse_meat" && r.id != "skl_reserved_1"));
        // Untouched neighbours stay.
        assert!(trimmed.records.iter().any(|r| r.id == "itm_tutorial_sword_2"));
        assert!(trimmed.records.iter().any(|r| r.id == "fac_kingdom_2"));
    }

    #[test]
    fn troop_seeds_fill_every_atlas_position_with_unique_token_ids() {
        // Tur9-T33 (reference-fill): all 1072 atlas positions seeded by token identity, so
        // the still-Native tables' `trp_` references resolve; the 4 hardwired troops keep
        // their kit places. The smoke build proves the wiring.
        let seeds = seed_records();
        let troops: Vec<&crate::core_build_empty::SeedRecord> =
            seeds.iter().filter(|s| s.table == "troops").collect();
        assert_eq!(troops.len(), 1072, "every ID_troops position");
        let mut ids = std::collections::BTreeSet::new();
        for (position, seed) in troops.iter().enumerate() {
            assert_eq!(seed.position, position);
            assert_eq!(seed.module, "module_troops");
            assert_eq!(seed.var, "troops");
            assert!(ids.insert(&seed.id), "duplicate seed id {}", seed.id);
        }
        for p in placeholders_for_table("troops") {
            let seed = &troops[p.position];
            assert_eq!(seed.id, p.engine_id, "position {}", p.position);
            assert_eq!(
                seed.value,
                format!("[\"{0}\", \"{0}\", \"{0}\", 0, 0, 0, 0, [], 0, 0, 0, 0]", p.uw_name)
            );
        }
        assert_eq!(troops[1071].id, "trp_coop_companion_equipment_sets_end");
    }

    #[test]
    fn party_seeds_fill_every_atlas_position_with_unique_token_ids() {
        // Tur10-T37 (reference-fill): all 240 atlas positions seeded by token identity; the
        // 3 hardwired parties keep their kit places. The smoke build proves the wiring.
        let seeds = seed_records();
        let parties: Vec<&crate::core_build_empty::SeedRecord> =
            seeds.iter().filter(|s| s.table == "parties").collect();
        assert_eq!(parties.len(), 240, "every ID_parties position");
        let mut ids = std::collections::BTreeSet::new();
        for (position, seed) in parties.iter().enumerate() {
            assert_eq!(seed.position, position);
            assert_eq!(seed.module, "module_parties");
            assert_eq!(seed.var, "parties");
            assert!(ids.insert(&seed.id), "duplicate seed id {}", seed.id);
        }
        for p in placeholders_for_table("parties") {
            let seed = &parties[p.position];
            assert_eq!(seed.id, p.engine_id, "position {}", p.position);
            assert_eq!(
                seed.value,
                format!("[\"{0}\", \"{0}\", 0, 0, 0, 0, 0, 0, 0, (0, 0), []]", p.uw_name)
            );
        }
        assert_eq!(parties[239].id, "p_reserved_5");
    }

    #[test]
    fn party_template_seeds_fill_every_atlas_position_with_unique_token_ids() {
        // Tur10-T38 (reference-fill): all 63 atlas positions seeded by token identity; the
        // 4 hardwired templates keep their kit places. The smoke build proves the wiring.
        let seeds = seed_records();
        let templates: Vec<&crate::core_build_empty::SeedRecord> =
            seeds.iter().filter(|s| s.table == "party_templates").collect();
        assert_eq!(templates.len(), 63, "every ID_party_templates position");
        let mut ids = std::collections::BTreeSet::new();
        for (position, seed) in templates.iter().enumerate() {
            assert_eq!(seed.position, position);
            assert_eq!(seed.module, "module_party_templates");
            assert_eq!(seed.var, "party_templates");
            assert!(ids.insert(&seed.id), "duplicate seed id {}", seed.id);
        }
        for p in placeholders_for_table("party_templates") {
            let seed = &templates[p.position];
            assert_eq!(seed.id, p.engine_id, "position {}", p.position);
            assert_eq!(seed.value, format!("[\"{0}\", \"{0}\", 0, 0, 0, 0, []]", p.uw_name));
        }
        assert_eq!(templates[62].id, "pt_leaded_looters");
    }

    #[test]
    fn menu_seeds_fill_every_atlas_position_with_unique_token_ids() {
        // Tur12-Q2 (reference-fill): all 217 atlas positions seeded by token identity; the
        // 2 hardwired menus keep their kit places. The smoke build proves the wiring.
        let seeds = seed_records();
        let menus: Vec<&crate::core_build_empty::SeedRecord> =
            seeds.iter().filter(|s| s.table == "menus").collect();
        assert_eq!(menus.len(), 217, "every ID_menus position");
        let mut ids = std::collections::BTreeSet::new();
        for (position, seed) in menus.iter().enumerate() {
            assert_eq!(seed.position, position);
            assert_eq!(seed.module, "module_game_menus");
            assert_eq!(seed.var, "game_menus");
            assert!(ids.insert(&seed.id), "duplicate seed id {}", seed.id);
        }
        for p in placeholders_for_table("menus") {
            let seed = &menus[p.position];
            assert_eq!(seed.id, p.engine_id, "position {}", p.position);
            assert_eq!(seed.value, format!("[\"{0}\", 0, \"{0}\", \"none\", [], []]", p.uw_name));
        }
        assert_eq!(menus[216].id, "menu_notification_relieved_as_marshal");
    }

    #[test]
    fn mission_template_seeds_fill_every_atlas_position_with_unique_token_ids() {
        // Tur12-Q3 (reference-fill): all 50 atlas positions seeded by token identity; the
        // 2 hardwired templates keep their kit places. The smoke build proves the wiring.
        let seeds = seed_records();
        let templates: Vec<&crate::core_build_empty::SeedRecord> =
            seeds.iter().filter(|s| s.table == "mission_templates").collect();
        assert_eq!(templates.len(), 50, "every ID_mission_templates position");
        let mut ids = std::collections::BTreeSet::new();
        for (position, seed) in templates.iter().enumerate() {
            assert_eq!(seed.position, position);
            assert_eq!(seed.module, "module_mission_templates");
            assert_eq!(seed.var, "mission_templates");
            assert!(ids.insert(&seed.id), "duplicate seed id {}", seed.id);
        }
        // Paired seeds (2026-12-13): the mission-type field carries the kit int
        // (-1/8) from the token pair, not the old type-0 pilot.
        let pairs = paired_tokens(MISSION_TEMPLATES_ATLAS_TOKENS);
        for p in placeholders_for_table("mission_templates") {
            let seed = &templates[p.position];
            assert_eq!(seed.id, p.engine_id, "position {}", p.position);
            assert_eq!(
                seed.value,
                format!("[\"{1}\", 0, {0}, \"{1}\", [], []]", pairs[p.position].1, p.uw_name)
            );
        }
        assert_eq!(templates[49].id, "mst_multiplayer_duel");
    }

    #[test]
    fn scene_seeds_fill_every_atlas_position_with_unique_token_ids() {
        // Tur13-R1 (reference-fill): all 554 atlas positions seeded by token identity (no
        // hardwired scenes — the fill preserves every scn_ name other tables reference).
        let seeds = seed_records();
        let scenes: Vec<&crate::core_build_empty::SeedRecord> =
            seeds.iter().filter(|s| s.table == "scenes").collect();
        assert_eq!(scenes.len(), 554, "every ID_scenes position");
        let mut ids = std::collections::BTreeSet::new();
        for (position, seed) in scenes.iter().enumerate() {
            assert_eq!(seed.position, position);
            assert_eq!(seed.module, "module_scenes");
            assert_eq!(seed.var, "scenes");
            assert!(ids.insert(&seed.id), "duplicate seed id {}", seed.id);
        }
        assert_eq!(scenes[0].id, "scn_random_scene");
        assert_eq!(
            scenes[0].value,
            "[\"random_scene\", 0, \"none\", \"none\", (0, 0), (0, 0), 0, \"random_scene\", [], []]"
        );
        assert_eq!(scenes[553].id, "scn_enterprise_oil_press");
    }

    #[test]
    fn presentation_seeds_fill_every_atlas_position_with_unique_token_ids() {
        // Tur13-R3 (reference-fill): all 49 atlas positions seeded by token identity.
        let seeds = seed_records();
        let presentations: Vec<&crate::core_build_empty::SeedRecord> =
            seeds.iter().filter(|s| s.table == "presentations").collect();
        assert_eq!(presentations.len(), 49, "every ID_presentations position");
        let mut ids = std::collections::BTreeSet::new();
        for (position, seed) in presentations.iter().enumerate() {
            assert_eq!(seed.position, position);
            assert_eq!(seed.module, "module_presentations");
            assert_eq!(seed.var, "presentations");
            assert!(ids.insert(&seed.id), "duplicate seed id {}", seed.id);
        }
        assert_eq!(presentations[0].id, "prsnt_game_credits");
        assert_eq!(presentations[0].value, "[\"game_credits\", 0, 0, []]");
        assert_eq!(presentations[48].id, "prsnt_multiplayer_ccoop_victory_message");
    }

    #[test]
    fn remaining_simple_tables_fill_every_atlas_position() {
        // Tur14-S1: the last simple tables join the reference-fill in one batch. Counts and
        // first ids are the atlas evidence (measured 2026-12-11); every id stays unique.
        let seeds = seed_records();
        let expected: &[(&str, usize, &str, &str, &str)] = &[
            // (table, count, module, var, first id)
            ("sounds", 200, "module_sounds", "sounds", "snd_click"),
            ("meshes", 555, "module_meshes", "meshes", "mesh_pic_bandits"),
            ("scene_props", 1046, "module_scene_props", "scene_props", "spr_invalid_object"),
            ("map_icons", 189, "module_map_icons", "map_icons", "icon_player"),
            ("particle_systems", 60, "module_particle_systems", "particle_systems", "psys_game_rain"),
            ("tableau_materials", 55, "module_tableau_materials", "tableaus", "tableau_game_character_sheet"),
            ("music", 74, "module_music", "tracks", "track_bogus"),
            ("quests", 91, "module_quests", "quests", "qst_deliver_message"),
            ("info_pages", 6, "module_info_pages", "info_pages", "ip_morale"),
            ("postfx_params", 9, "module_postfx", "postfx_params", "pfx_default"),
        ];
        for (table, count, module, var, first_id) in expected {
            let rows: Vec<&crate::core_build_empty::SeedRecord> =
                seeds.iter().filter(|s| &s.table == table).collect();
            assert_eq!(rows.len(), *count, "{table} position count");
            let mut ids = std::collections::BTreeSet::new();
            for (position, seed) in rows.iter().enumerate() {
                assert_eq!(seed.position, position, "{table} position order");
                assert_eq!(&seed.module, module, "{table} module");
                assert_eq!(&seed.var, var, "{table} var");
                assert!(ids.insert(&seed.id), "{table} duplicate seed id {}", seed.id);
            }
            assert_eq!(rows[0].id, *first_id, "{table} first id");
        }
    }

    #[test]
    fn paired_seeds_carry_the_kit_reference_field_not_the_record_id() {
        // Empty-base boot evidence (owner CHECKUP 2026-12-13): the identity seed wrote
        // `main_menu_background` as its own mesh resource, and the engine failed with
        // `get_object failed for mesh: main_menu_background` on the main menu. Paired
        // tokens carry the kit record's real second field (atlas value[2], copied by
        // py/refresh_seed_tokens.py); pin one row per paired table.
        let seeds = seed_records();
        let by_id = |id: &str| {
            seeds
                .iter()
                .find(|s| s.id == id)
                .unwrap_or_else(|| panic!("seed {id} exists"))
                .value
                .clone()
        };
        assert_eq!(
            by_id("mesh_main_menu_background"),
            "[\"main_menu_background\", 0, \"main_menu_nord\", 0, 0, 0, 0, 0, 0, 1, 1, 1]"
        );
        assert_eq!(
            by_id("mesh_loading_background"),
            "[\"loading_background\", 0, \"load_screen_2\", 0, 0, 0, 0, 0, 0, 1, 1, 1]"
        );
        assert_eq!(by_id("icon_gray_knight"), "[\"gray_knight\", 0, \"knight_a\", 1, 0, 0, 0, 0]");
        assert_eq!(by_id("spr_chest_a"), "[\"chest_a\", 0, \"chest_gothic\", \"0\", []]");
        assert!(by_id("psys_game_rain").contains("\"prtcl_rain\""), "particle mesh field: {}", by_id("psys_game_rain"));
        assert_eq!(by_id("snd_click"), "[\"click\", 0, [\"drum_3.ogg\"]]");
        assert!(
            by_id("tableau_game_character_sheet").contains("\"tableau_with_transparency\""),
            "tableau mesh field: {}",
            by_id("tableau_game_character_sheet")
        );
        assert_eq!(by_id("track_bogus"), "[\"bogus\", \"cant_find_this.ogg\", 0, 0]");
        // Mission types are kit ints (-1 for 44 Native templates, 8 for the rest), never 0.
        let templates: Vec<&crate::core_build_empty::SeedRecord> =
            seeds.iter().filter(|s| s.table == "mission_templates").collect();
        assert_eq!(templates.len(), 50);
        assert!(
            templates.iter().all(|s| !s.value.contains(", 0, 0,\"") && !s.value.contains(", 0, 0, \"")),
            "no mission template keeps the old type-0 pilot: {:?}",
            templates.iter().take(3).map(|s| &s.value).collect::<Vec<_>>()
        );
        assert!(
            templates.iter().any(|s| s.value.contains(", -1, ")),
            "mission types carried: {:?}",
            templates.iter().take(3).map(|s| &s.value).collect::<Vec<_>>()
        );
    }

    #[test]
    fn dialog_seeds_fill_every_atlas_line_with_its_triple() {
        // Tur15-U1 (line-fill): all 2.773 atlas lines seeded with their (partner, start, end)
        // triples and pilot text; ids are line_<pos> (patches() requires unique ids).
        let seeds = seed_records();
        let dialogs: Vec<&crate::core_build_empty::SeedRecord> =
            seeds.iter().filter(|s| s.table == "dialogs").collect();
        assert_eq!(dialogs.len(), 2773, "every module_dialogs line");
        let mut ids = std::collections::BTreeSet::new();
        for (position, seed) in dialogs.iter().enumerate() {
            assert_eq!(seed.position, position);
            assert_eq!(seed.module, "module_dialogs");
            assert_eq!(seed.var, "dialogs");
            assert!(ids.insert(&seed.id), "duplicate seed id {}", seed.id);
        }
        assert_eq!(dialogs[0].id, "line_0");
        assert_eq!(dialogs[0].value, "(4095, \"start\", [], \"line_0\", \"close_window\", [])");
        assert_eq!(dialogs[2772].id, "line_2772");
    }

    #[test]
    fn animation_seeds_fill_every_atlas_position_with_unique_token_ids() {
        // Tur16-V1 (reference-fill): all 670 atlas positions seeded by token identity; the
        // anchor `stand` keeps place 0. The smoke build proves the wiring.
        let seeds = seed_records();
        let animations: Vec<&crate::core_build_empty::SeedRecord> =
            seeds.iter().filter(|s| s.table == "animations").collect();
        assert_eq!(animations.len(), 670, "every ID_animations position");
        let mut ids = std::collections::BTreeSet::new();
        for (position, seed) in animations.iter().enumerate() {
            assert_eq!(seed.position, position);
            assert_eq!(seed.module, "module_animations");
            assert_eq!(seed.var, "animations");
            assert!(ids.insert(&seed.id), "duplicate seed id {}", seed.id);
        }
        assert_eq!(animations[0].id, "anim_stand");
        assert_eq!(animations[0].value, "[\"stand\", 0, 0, [0, \"stand\", 0, 0, 0]]");
        assert_eq!(animations[669].id, "anim_unused_horse_anim_100");
    }

    #[test]
    fn dialog_states_and_animations_rule_match_the_toml() {
        let (_, dialog_names, fill_kit) = read_hardwired_toml();
        assert!(fill_kit, "hardwired.toml must carry the animations fill = \"kit\" rule");
        assert_eq!(ANIMATIONS_FILL, "kit");
        assert_eq!(DIALOG_STATES.len(), 15);
        let names: Vec<&str> = DIALOG_STATES.iter().map(|s| s.name).collect();
        assert_eq!(names, dialog_names.iter().map(String::as_str).collect::<Vec<_>>());
        for (i, state) in DIALOG_STATES.iter().enumerate() {
            assert_eq!(state.position, i, "dialog state {} position", state.name);
            assert_eq!(state.evidence, "process_dialogs.py:68");
        }
        assert_eq!(DIALOG_STATES[0].name, "start");
    }
}
