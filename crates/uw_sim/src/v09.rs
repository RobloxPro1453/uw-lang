//! V09 operation handler: remaining kit families (map/math/core, screen/UI
//! input, players, multiplayer/server/team, options, geometry/time, sound,
//! graphics/particles, prop deform, spawn/battle, quest/encounter, economy
//! helpers). Every arm cites the kit signature and records literal state or
//! deterministic truth; engine rendering, audio, networking, physics and AI
//! are never simulated (choices marked "guess" in the arm comment).

use std::collections::{BTreeMap, BTreeSet};

use super::{require_arity, require_arity_range, um_to_fp};
use crate::{
    ItemDetails, MissileRecord, MpMessage, NoteRecord, Op, PlayerState, Pos, PropDeform,
    PropOrigin, SimError, SlotSpace, SpawnedItemRecord, TeamOrderState, Vm,
};

impl Vm {
    /// Snapshot of one player's recorded state. A never-touched id other than
    /// the local player 0 reads the neutral default with `active = false`.
    fn player_snapshot(&self, id: i64) -> PlayerState {
        self.v09.players.get(&id).cloned().unwrap_or_else(|| PlayerState {
            active: id == 0,
            ..PlayerState::default()
        })
    }

    /// Mutable player record, creating a default (active) entry on first write.
    fn player_entry(&mut self, id: i64) -> &mut PlayerState {
        self.v09.players.entry(id).or_default()
    }

    /// Mints a fresh agent id and records an agent spawned with `troop_id` at
    /// `spawn_position` (spawn_agent / spawn_horse / player_spawn_new_agent).
    fn spawn_agent_common(&mut self, troop_id: i64) -> i64 {
        let mut id = self.v09.next_spawn_agent_id;
        while id <= 0 || self.agents.contains(&id) || self.agent_states.contains_key(&id) {
            id = id.wrapping_add(1).max(1);
        }
        self.v09.next_spawn_agent_id = id.wrapping_add(1);
        self.agents.push(id);
        let st = self.agent_states.entry(id).or_default();
        st.troop = troop_id;
        let pos = self.v09.spawn_position;
        self.agent_positions.insert(id, pos);
        id
    }

    /// Mints a fresh party id for companion/spawned parties.
    fn spawn_party_id(&mut self) -> i64 {
        let mut id = self.v09.next_spawn_party_id;
        while id <= 0 || self.parties.contains(&id) || self.party_states.contains_key(&id) {
            id = id.wrapping_add(1).max(1);
        }
        self.v09.next_spawn_party_id = id.wrapping_add(1);
        self.parties.push(id);
        id
    }

    /// Distinct team ids of active, living agents currently recorded.
    fn active_team_ids(&self) -> Vec<i64> {
        let mut teams: BTreeSet<i64> = BTreeSet::new();
        for &ag in &self.agents {
            let st = self.agent_state(ag);
            if st.active && st.alive && !st.is_horse {
                teams.insert(st.team);
            }
        }
        teams.into_iter().collect()
    }

    /// Snapshot of a team order record (zero defaults for an unseen pair).
    fn team_order_snapshot(&self, team: i64, sub: i64) -> TeamOrderState {
        self.v09.team_orders.get(&(team, sub)).cloned().unwrap_or_default()
    }

    /// Executes one V09 operation. Returns `Ok(None)` when `name` is not a V09
    /// op so the caller reports `UnsupportedOp`; `Ok(Some(result))` uses the
    /// same result convention as `exec_single` (None statement, Some condition).
    pub(super) fn exec_v09(
        &mut self,
        op: &Op,
        locals: &mut BTreeMap<String, i64>,
    ) -> Result<Option<Option<bool>>, SimError> {
        let name = op.name.as_str();
        match name {
            // ================= Screen / UI input (13.1) =================
            // header_operations.py:1081-1098 (change_screen_*): recorded screen
            // dispatch: current_screen is the op suffix, screen_args the written
            // operands (guess: no engine screen graph is modeled).
            "change_screen_buy_mercenaries" | "change_screen_controls" | "change_screen_map"
            | "change_screen_options" | "change_screen_quit" | "change_screen_trade_prisoners"
            | "change_screen_training" | "change_screen_view_character" => {
                require_arity(op, 0)?;
                self.v09.current_screen = name.strip_prefix("change_screen_").unwrap_or(name).to_owned();
                self.v09.screen_args.clear();
                if name == "change_screen_quit" {
                    self.v09.screen_quit = true;
                }
                Ok(Some(None))
            }
            "change_screen_equip_other" | "change_screen_exchange_with_party"
            | "change_screen_loot" | "change_screen_trade" => {
                require_arity(op, 1)?;
                let v = self.read_val(locals, &op.args[0]);
                self.v09.current_screen = name.strip_prefix("change_screen_").unwrap_or(name).to_owned();
                self.v09.screen_args = vec![v];
                Ok(Some(None))
            }
            "change_screen_exchange_members" => {
                require_arity_range(op, 1, 2)?;
                let leader = self.read_val(locals, &op.args[0]);
                let party = op.args.get(1).map(|a| self.read_val(locals, a)).unwrap_or(0);
                self.v09.current_screen = "exchange_members".to_owned();
                self.v09.screen_args = vec![leader, party];
                Ok(Some(None))
            }
            "change_screen_give_members" => {
                require_arity_range(op, 0, 1)?;
                let party = op.args.first().map(|a| self.read_val(locals, a)).unwrap_or(0);
                self.v09.current_screen = "give_members".to_owned();
                self.v09.screen_args = vec![party];
                Ok(Some(None))
            }
            "change_screen_notes" => {
                require_arity(op, 2)?;
                let note_type = self.read_val(locals, &op.args[0]);
                let object = self.read_val(locals, &op.args[1]);
                self.v09.current_screen = "notes".to_owned();
                self.v09.screen_args = vec![note_type, object];
                Ok(Some(None))
            }
            "change_screen_map_conversation" => {
                require_arity(op, 1)?;
                let troop = self.read_val(locals, &op.args[0]);
                self.v09.current_screen = "map_conversation".to_owned();
                self.v09.screen_args = vec![troop];
                self.v09.conversation_active = true;
                self.v09.conversation_troop = troop;
                Ok(Some(None))
            }
            "clear_omitted_keys" => {
                require_arity(op, 0)?;
                self.v09.omitted_keys_once.clear();
                Ok(Some(None))
            }
            "close_item_details" => {
                require_arity(op, 0)?;
                self.v09.item_details = None;
                Ok(Some(None))
            }
            "close_order_menu" => {
                require_arity(op, 0)?;
                self.v09.order_menu_open = false;
                Ok(Some(None))
            }
            "context_menu_add_item" => {
                require_arity(op, 2)?;
                let text = self.text_operand(&op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                self.v09.context_menu_items.push((text, value));
                Ok(Some(None))
            }
            "conversation_screen_is_active" => {
                require_arity(op, 0)?;
                Ok(Some(Some(self.v09.conversation_active)))
            }
            "cur_item_add_mesh" => {
                require_arity_range(op, 1, 3)?;
                let mesh = self.text_operand(&op.args[0]);
                let lod_begin = op.args.get(1).map(|a| self.read_val(locals, a)).unwrap_or(0);
                let lod_end = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0);
                self.v09.cur_item_meshes.push((mesh, lod_begin, lod_end));
                Ok(Some(None))
            }
            "cur_item_set_material" => {
                require_arity_range(op, 2, 4)?;
                let material = self.text_operand(&op.args[0]);
                let sub_mesh = self.read_val(locals, &op.args[1]);
                let lod_begin = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0);
                let lod_end = op.args.get(3).map(|a| self.read_val(locals, a)).unwrap_or(0);
                self.v09.cur_item_materials.push((material, sub_mesh, lod_begin, lod_end));
                Ok(Some(None))
            }
            "disable_menu_option" => {
                require_arity(op, 0)?;
                self.v09.menu_option_disabled_count = self.v09.menu_option_disabled_count.saturating_add(1);
                Ok(Some(None))
            }
            // header_operations.py:1410-1425 face_keys_*: decoded record per
            // string register (guess: field layout is not in the kit).
            "face_keys_get_hair" | "face_keys_get_beard" | "face_keys_get_face_texture"
            | "face_keys_get_hair_texture" | "face_keys_get_hair_color"
            | "face_keys_get_skin_color" | "face_keys_get_age" => {
                require_arity(op, 2)?;
                let sreg = self.read_str_reg(locals, &op.args[1], name)?;
                let fk = self.v09.face_keys.get(&sreg).cloned().unwrap_or_default();
                let v = match name {
                    "face_keys_get_hair" => fk.hair,
                    "face_keys_get_beard" => fk.beard,
                    "face_keys_get_face_texture" => fk.face_texture,
                    "face_keys_get_hair_texture" => fk.hair_texture,
                    "face_keys_get_hair_color" => fk.hair_color,
                    "face_keys_get_skin_color" => fk.skin_color,
                    _ => fk.age,
                };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "face_keys_get_morph_key" => {
                require_arity(op, 3)?;
                let sreg = self.read_str_reg(locals, &op.args[1], name)?;
                let key_no = self.read_val(locals, &op.args[2]);
                if !(0..=7).contains(&key_no) {
                    return Err(SimError::InvalidValue { op: name.to_owned(), arg: "key_no", value: key_no });
                }
                let v = self.v09.face_keys.get(&sreg).map(|k| k.morph[key_no as usize]).unwrap_or(0);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "face_keys_set_hair" | "face_keys_set_beard" | "face_keys_set_face_texture"
            | "face_keys_set_hair_texture" | "face_keys_set_hair_color"
            | "face_keys_set_skin_color" | "face_keys_set_age" => {
                require_arity(op, 2)?;
                let sreg = self.read_str_reg(locals, &op.args[0], name)?;
                let value = self.read_val(locals, &op.args[1]);
                let fk = self.v09.face_keys.entry(sreg).or_default();
                match name {
                    "face_keys_set_hair" => fk.hair = value,
                    "face_keys_set_beard" => fk.beard = value,
                    "face_keys_set_face_texture" => fk.face_texture = value,
                    "face_keys_set_hair_texture" => fk.hair_texture = value,
                    "face_keys_set_hair_color" => fk.hair_color = value,
                    "face_keys_set_skin_color" => fk.skin_color = value,
                    _ => fk.age = value,
                }
                Ok(Some(None))
            }
            "face_keys_set_morph_key" => {
                require_arity(op, 3)?;
                let sreg = self.read_str_reg(locals, &op.args[0], name)?;
                let key_no = self.read_val(locals, &op.args[1]);
                let value = self.read_val(locals, &op.args[2]);
                if !(0..=7).contains(&key_no) {
                    return Err(SimError::InvalidValue { op: name.to_owned(), arg: "key_no", value: key_no });
                }
                let fk = self.v09.face_keys.entry(sreg).or_default();
                fk.morph[key_no as usize] = value;
                Ok(Some(None))
            }
            "game_key_clicked" => {
                require_arity(op, 1)?;
                let id = self.read_val(locals, &op.args[0]);
                Ok(Some(Some(self.v09.game_keys_clicked.contains(&id))))
            }
            "game_key_get_mapped_key_name" => {
                require_arity(op, 2)?;
                let sreg = self.read_str_reg(locals, &op.args[0], name)?;
                let gk = self.read_val(locals, &op.args[1]);
                let text = self
                    .v09
                    .game_key_names
                    .get(&gk)
                    .cloned()
                    .unwrap_or_else(|| format!("game_key_{gk}"));
                self.strings[sreg] = text;
                Ok(Some(None))
            }
            "game_key_is_down" => {
                require_arity(op, 1)?;
                let id = self.read_val(locals, &op.args[0]);
                Ok(Some(Some(self.v09.game_keys_down.contains(&id))))
            }
            "is_zoom_disabled" => {
                require_arity(op, 0)?;
                Ok(Some(Some(self.v09.zoom_disabled)))
            }
            "key_clicked" => {
                require_arity(op, 1)?;
                let id = self.read_val(locals, &op.args[0]);
                Ok(Some(Some(self.v09.keys_clicked.contains(&id))))
            }
            "key_is_down" => {
                require_arity(op, 1)?;
                let id = self.read_val(locals, &op.args[0]);
                Ok(Some(Some(self.v09.keys_down.contains(&id))))
            }
            "mouse_get_position" => {
                require_arity(op, 1)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                self.positions[p] = self.v09.mouse_position;
                Ok(Some(None))
            }
            "mouse_get_world_projection" => {
                require_arity(op, 2)?;
                let p1 = self.read_pos_reg(locals, &op.args[0], name)?;
                let p2 = self.read_pos_reg(locals, &op.args[1], name)?;
                self.positions[p1] = self.v09.mouse_world_camera;
                self.positions[p2] = self.v09.mouse_world_projection;
                Ok(Some(None))
            }
            "omit_key_once" => {
                require_arity(op, 1)?;
                let id = self.read_val(locals, &op.args[0]);
                self.v09.omitted_keys_once.insert(id);
                Ok(Some(None))
            }
            "position_get_screen_projection" => {
                require_arity(op, 2)?;
                let dst = self.read_pos_reg(locals, &op.args[0], name)?;
                let src = self.read_pos_reg(locals, &op.args[1], name)?;
                let pos = self.positions[src];
                self.positions[dst] = pos;
                self.v09.screen_projection = pos;
                Ok(Some(None))
            }
            "set_background_mesh" => {
                require_arity(op, 1)?;
                self.v09.background_mesh = self.read_val(locals, &op.args[0]);
                Ok(Some(None))
            }
            "set_conversation_speaker_agent" => {
                require_arity(op, 1)?;
                self.v09.conversation_agent = self.read_val(locals, &op.args[0]);
                Ok(Some(None))
            }
            "set_conversation_speaker_troop" => {
                require_arity(op, 1)?;
                self.v09.conversation_troop = self.read_val(locals, &op.args[0]);
                Ok(Some(None))
            }
            "set_current_color" => {
                require_arity(op, 3)?;
                let r = self.read_val(locals, &op.args[0]);
                let g = self.read_val(locals, &op.args[1]);
                let b = self.read_val(locals, &op.args[2]);
                self.v09.current_color = (r, g, b);
                Ok(Some(None))
            }
            "set_passage_menu" => {
                require_arity(op, 1)?;
                self.v09.passage_menu = self.read_val(locals, &op.args[0]);
                Ok(Some(None))
            }
            "set_zoom_amount" => {
                require_arity(op, 1)?;
                self.v09.zoom_amount_fp = self.read_val(locals, &op.args[0]);
                Ok(Some(None))
            }
            "show_item_details" => {
                require_arity(op, 3)?;
                let item = self.read_val(locals, &op.args[0]);
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let price = self.read_val(locals, &op.args[2]);
                self.v09.item_details = Some(ItemDetails {
                    kind: "item".to_owned(),
                    item,
                    modifier: 0,
                    troop: -1,
                    position: self.positions[p],
                    price,
                });
                Ok(Some(None))
            }
            "show_item_details_with_modifier" => {
                require_arity(op, 4)?;
                let item = self.read_val(locals, &op.args[0]);
                let modifier = self.read_val(locals, &op.args[1]);
                let p = self.read_pos_reg(locals, &op.args[2], name)?;
                let price = self.read_val(locals, &op.args[3]);
                self.v09.item_details = Some(ItemDetails {
                    kind: "item_modifier".to_owned(),
                    item,
                    modifier,
                    troop: -1,
                    position: self.positions[p],
                    price,
                });
                Ok(Some(None))
            }
            "show_troop_details" => {
                require_arity(op, 3)?;
                let troop = self.read_val(locals, &op.args[0]);
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let price = self.read_val(locals, &op.args[2]);
                self.v09.item_details = Some(ItemDetails {
                    kind: "troop".to_owned(),
                    item: -1,
                    modifier: 0,
                    troop,
                    position: self.positions[p],
                    price,
                });
                Ok(Some(None))
            }
            "store_conversation_agent" => {
                require_arity(op, 1)?;
                let v = self.v09.conversation_agent;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_conversation_troop" => {
                require_arity(op, 1)?;
                let v = self.v09.conversation_troop;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_repeat_object" => {
                require_arity(op, 1)?;
                let v = self.v09.repeat_object;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_zoom_amount" => {
                require_arity(op, 1)?;
                let v = self.v09.zoom_amount_fp;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }

            // ================= Players & profile (13.2) =================
            "player_add_spawn_item" => {
                require_arity(op, 3)?;
                let player = self.read_val(locals, &op.args[0]);
                let slot = self.read_val(locals, &op.args[1]);
                let item = self.read_val(locals, &op.args[2]);
                self.player_entry(player).spawn_items.insert(slot, item);
                Ok(Some(None))
            }
            "player_control_agent" => {
                require_arity(op, 2)?;
                let player = self.read_val(locals, &op.args[0]);
                let agent = self.read_val(locals, &op.args[1]);
                self.player_entry(player).agent_id = agent;
                self.agent_state_mut(agent).player_id = player;
                Ok(Some(None))
            }
            "player_get_agent_id" | "player_get_banner_id" | "player_get_death_count"
            | "player_get_gender" | "player_get_kill_count" | "player_get_ping"
            | "player_get_score" | "player_get_team_no" | "player_get_troop_id"
            | "player_get_unique_id" | "player_get_value_of_original_items" => {
                require_arity(op, 2)?;
                let player = self.read_val(locals, &op.args[1]);
                let st = self.player_snapshot(player);
                let v = match name {
                    "player_get_agent_id" => st.agent_id,
                    "player_get_banner_id" => st.banner_id,
                    "player_get_death_count" => st.death_count,
                    "player_get_gender" => st.gender,
                    "player_get_kill_count" => st.kill_count,
                    "player_get_ping" => st.ping,
                    "player_get_score" => st.score,
                    "player_get_team_no" => st.team_no,
                    "player_get_troop_id" => st.troop_id,
                    "player_get_unique_id" => st.unique_id,
                    _ => st.value_of_original_items,
                };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "player_get_is_muted" => {
                require_arity(op, 2)?;
                let player = self.read_val(locals, &op.args[1]);
                let v = i64::from(self.player_snapshot(player).is_muted);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "player_get_item_id" => {
                require_arity(op, 3)?;
                let player = self.read_val(locals, &op.args[1]);
                let slot = self.read_val(locals, &op.args[2]);
                let st = self.player_snapshot(player);
                let v = st
                    .spawn_items
                    .get(&slot)
                    .or_else(|| st.picked_up_items.get(&slot))
                    .copied()
                    .unwrap_or(-1);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "player_get_slot" => {
                require_arity(op, 3)?;
                let player = self.read_val(locals, &op.args[1]);
                let slot = self.read_val(locals, &op.args[2]);
                let v = self.slot(SlotSpace::Player, player, slot);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "player_set_slot" => {
                require_arity(op, 3)?;
                let player = self.read_val(locals, &op.args[0]);
                let slot = self.read_val(locals, &op.args[1]);
                let v = self.read_val(locals, &op.args[2]);
                self.set_slot(SlotSpace::Player, player, slot, v);
                self.player_entry(player);
                Ok(Some(None))
            }
            "player_slot_eq" => {
                require_arity(op, 3)?;
                let player = self.read_val(locals, &op.args[0]);
                let slot = self.read_val(locals, &op.args[1]);
                let v = self.read_val(locals, &op.args[2]);
                Ok(Some(Some(self.slot(SlotSpace::Player, player, slot) == v)))
            }
            "player_slot_ge" => {
                require_arity(op, 3)?;
                let player = self.read_val(locals, &op.args[0]);
                let slot = self.read_val(locals, &op.args[1]);
                let v = self.read_val(locals, &op.args[2]);
                Ok(Some(Some(self.slot(SlotSpace::Player, player, slot) >= v)))
            }
            "player_has_item" => {
                require_arity(op, 1)?;
                let item = self.read_val(locals, &op.args[0]);
                let st = self.player_snapshot(0);
                let in_player = st.spawn_items.values().any(|&v| v == item)
                    || st.picked_up_items.values().any(|&v| v == item);
                let in_troop = self
                    .troop_state(0)
                    .inventory
                    .values()
                    .any(|s| s.item == item && s.amount > 0);
                Ok(Some(Some(in_player || in_troop)))
            }
            "player_is_active" => {
                require_arity(op, 1)?;
                let player = self.read_val(locals, &op.args[0]);
                let active = match self.v09.players.get(&player) {
                    Some(st) => st.active,
                    None => player == 0,
                };
                Ok(Some(Some(active)))
            }
            "player_is_admin" => {
                require_arity(op, 1)?;
                let player = self.read_val(locals, &op.args[0]);
                Ok(Some(Some(self.player_snapshot(player).is_admin)))
            }
            "player_is_busy_with_menus" => {
                require_arity(op, 1)?;
                let player = self.read_val(locals, &op.args[0]);
                Ok(Some(Some(self.player_snapshot(player).is_busy_with_menus)))
            }
            "player_item_slot_is_picked_up" => {
                require_arity(op, 2)?;
                let player = self.read_val(locals, &op.args[0]);
                let slot = self.read_val(locals, &op.args[1]);
                Ok(Some(Some(self.player_snapshot(player).picked_up_items.contains_key(&slot))))
            }
            "player_save_picked_up_items_for_next_spawn" => {
                require_arity(op, 1)?;
                let player = self.read_val(locals, &op.args[0]);
                let picked = self.player_snapshot(player).picked_up_items;
                self.player_entry(player).spawn_items.extend(picked);
                Ok(Some(None))
            }
            "player_set_death_count" | "player_set_kill_count" | "player_set_score" => {
                require_arity(op, 2)?;
                let player = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                let st = self.player_entry(player);
                match name {
                    "player_set_death_count" => st.death_count = value,
                    "player_set_kill_count" => st.kill_count = value,
                    _ => st.score = value,
                }
                Ok(Some(None))
            }
            "player_set_face_keys" => {
                require_arity(op, 2)?;
                let player = self.read_val(locals, &op.args[0]);
                let sreg = self.read_str_reg(locals, &op.args[1], name)?;
                let text = self.strings[sreg].clone();
                let st = self.player_entry(player);
                st.face_keys[0] = text;
                st.face_keys[1].clear();
                Ok(Some(None))
            }
            "player_set_is_admin" => {
                require_arity(op, 2)?;
                let player = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]) != 0;
                self.player_entry(player).is_admin = value;
                Ok(Some(None))
            }
            "player_set_is_muted" => {
                require_arity_range(op, 2, 3)?;
                let player = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]) != 0;
                let everyone = op.args.get(2).is_some_and(|a| self.read_val(locals, a) != 0);
                let st = self.player_entry(player);
                st.is_muted = value;
                st.mute_for_everyone = everyone;
                Ok(Some(None))
            }
            "player_set_team_no" => {
                require_arity(op, 2)?;
                let player = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                self.player_entry(player).team_no = value;
                Ok(Some(None))
            }
            "player_set_troop_id" => {
                require_arity(op, 2)?;
                let player = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                self.player_entry(player).troop_id = value;
                Ok(Some(None))
            }
            "player_spawn_new_agent" => {
                require_arity(op, 2)?;
                let player = self.read_val(locals, &op.args[0]);
                let entry_point = self.read_val(locals, &op.args[1]);
                let troop = self.player_snapshot(player).troop_id;
                let agent = self.spawn_agent_common(troop);
                let st = self.agent_state_mut(agent);
                st.player_id = player;
                st.entry_no = entry_point;
                self.player_entry(player).agent_id = agent;
                Ok(Some(None))
            }
            "profile_get_banner_id" => {
                require_arity(op, 1)?;
                let v = self.v09.profile_banner_id;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "profile_set_banner_id" => {
                require_arity(op, 1)?;
                self.v09.profile_banner_id = self.read_val(locals, &op.args[0]);
                Ok(Some(None))
            }
            "set_player_troop" => {
                require_arity(op, 1)?;
                let troop = self.read_val(locals, &op.args[0]);
                self.player_entry(0).troop_id = troop;
                Ok(Some(None))
            }

            // ============ Multiplayer / server / teams (13.3) ============
            // header_operations.py:202-205 (ban/kick/save_ban_info) and :145
            // (get_max_players): recorded dispatch only; no network/server.
            "ban_player" => {
                require_arity(op, 3)?;
                let a = self.read_val(locals, &op.args[0]);
                let b = self.read_val(locals, &op.args[1]);
                let c = self.read_val(locals, &op.args[2]);
                self.v09.mp_actions.push(("ban_player".to_owned(), vec![a, b, c]));
                Ok(Some(None))
            }
            "ban_player_using_saved_ban_info" => {
                require_arity(op, 0)?;
                self.v09.mp_actions.push(("ban_player_using_saved_ban_info".to_owned(), Vec::new()));
                Ok(Some(None))
            }
            "get_max_players" => {
                require_arity(op, 1)?;
                let v = self.v09.mp_max_players;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "kick_player" | "save_ban_info_of_player" => {
                require_arity(op, 1)?;
                let p = self.read_val(locals, &op.args[0]);
                self.v09.mp_actions.push((name.to_owned(), vec![p]));
                if name == "save_ban_info_of_player" {
                    self.v09.mp_saved_ban_info = true;
                }
                Ok(Some(None))
            }
            "multiplayer_clear_scene" | "multiplayer_make_everyone_enemy" => {
                require_arity(op, 0)?;
                self.v09.mp_actions.push((name.to_owned(), Vec::new()));
                if name == "multiplayer_make_everyone_enemy" {
                    let ids: Vec<i64> = self
                        .active_team_ids()
                        .into_iter()
                        .chain(std::iter::once(0))
                        .collect::<BTreeSet<_>>()
                        .into_iter()
                        .collect();
                    for &a in &ids {
                        for &b in &ids {
                            if a != b {
                                self.v09.team_relations.insert((a, b), -1);
                            }
                        }
                    }
                }
                Ok(Some(None))
            }
            "multiplayer_find_spawn_point" => {
                require_arity(op, 4)?;
                let _team = self.read_val(locals, &op.args[1]);
                let _examine = self.read_val(locals, &op.args[2]);
                let _horseman = self.read_val(locals, &op.args[3]);
                let v = self.v09.mp_spawn_point;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "multiplayer_get_my_gold" | "multiplayer_get_my_player" | "multiplayer_get_my_team"
            | "multiplayer_get_my_troop" => {
                require_arity(op, 1)?;
                let v = match name {
                    "multiplayer_get_my_gold" => self.v09.mp_my_gold,
                    "multiplayer_get_my_player" => self.v09.mp_my_player,
                    "multiplayer_get_my_team" => self.v09.mp_my_team,
                    _ => self.v09.mp_my_troop,
                };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "multiplayer_is_dedicated_server" => {
                require_arity(op, 0)?;
                Ok(Some(Some(self.v09.mp_dedicated_server)))
            }
            "multiplayer_is_server" => {
                require_arity(op, 0)?;
                Ok(Some(Some(self.v09.mp_is_server)))
            }
            "multiplayer_send_message_to_player" => {
                require_arity(op, 2)?;
                let player = self.read_val(locals, &op.args[0]);
                let ty = self.read_val(locals, &op.args[1]);
                self.v09.mp_messages.push(MpMessage {
                    to: Some(player),
                    kind: "message".to_owned(),
                    message_type: ty,
                    values: Vec::new(),
                    text: None,
                });
                Ok(Some(None))
            }
            "multiplayer_send_message_to_server" => {
                require_arity(op, 1)?;
                let ty = self.read_val(locals, &op.args[0]);
                self.v09.mp_messages.push(MpMessage {
                    to: None,
                    kind: "message".to_owned(),
                    message_type: ty,
                    values: Vec::new(),
                    text: None,
                });
                Ok(Some(None))
            }
            "multiplayer_send_int_to_player" | "multiplayer_send_2_int_to_player"
            | "multiplayer_send_3_int_to_player" | "multiplayer_send_4_int_to_player" => {
                let n = match name {
                    "multiplayer_send_int_to_player" => 3,
                    "multiplayer_send_2_int_to_player" => 4,
                    "multiplayer_send_3_int_to_player" => 5,
                    _ => 6,
                };
                require_arity(op, n)?;
                let player = self.read_val(locals, &op.args[0]);
                let ty = self.read_val(locals, &op.args[1]);
                let values: Vec<i64> = op.args[2..].iter().map(|a| self.read_val(locals, a)).collect();
                self.v09.mp_messages.push(MpMessage {
                    to: Some(player),
                    kind: format!("{}_int", values.len()),
                    message_type: ty,
                    values,
                    text: None,
                });
                Ok(Some(None))
            }
            "multiplayer_send_int_to_server" | "multiplayer_send_2_int_to_server"
            | "multiplayer_send_3_int_to_server" | "multiplayer_send_4_int_to_server" => {
                let n = match name {
                    "multiplayer_send_int_to_server" => 2,
                    "multiplayer_send_2_int_to_server" => 3,
                    "multiplayer_send_3_int_to_server" => 4,
                    _ => 5,
                };
                require_arity(op, n)?;
                let ty = self.read_val(locals, &op.args[0]);
                let values: Vec<i64> = op.args[1..].iter().map(|a| self.read_val(locals, a)).collect();
                self.v09.mp_messages.push(MpMessage {
                    to: None,
                    kind: format!("{}_int", values.len()),
                    message_type: ty,
                    values,
                    text: None,
                });
                Ok(Some(None))
            }
            "multiplayer_send_string_to_player" => {
                require_arity(op, 3)?;
                let player = self.read_val(locals, &op.args[0]);
                let ty = self.read_val(locals, &op.args[1]);
                let text = self.text_operand(&op.args[2]);
                self.v09.mp_messages.push(MpMessage {
                    to: Some(player),
                    kind: "string".to_owned(),
                    message_type: ty,
                    values: Vec::new(),
                    text: Some(text),
                });
                Ok(Some(None))
            }
            "multiplayer_send_string_to_server" => {
                require_arity(op, 2)?;
                let ty = self.read_val(locals, &op.args[0]);
                let text = self.text_operand(&op.args[1]);
                self.v09.mp_messages.push(MpMessage {
                    to: None,
                    kind: "string".to_owned(),
                    message_type: ty,
                    values: Vec::new(),
                    text: Some(text),
                });
                Ok(Some(None))
            }
            "multiplayer_set_my_troop" => {
                require_arity(op, 1)?;
                self.v09.mp_my_troop = self.read_val(locals, &op.args[0]);
                Ok(Some(None))
            }
            "num_active_teams_le" => {
                require_arity(op, 1)?;
                let v = self.read_val(locals, &op.args[0]);
                Ok(Some(Some(self.active_team_ids().len() as i64 <= v)))
            }
            "select_enemy" => {
                require_arity(op, 1)?;
                let v = self.read_val(locals, &op.args[0]);
                self.v09.mp_actions.push(("select_enemy".to_owned(), vec![v]));
                Ok(Some(None))
            }
            "server_add_message_to_log" => {
                require_arity(op, 1)?;
                let text = self.text_operand(&op.args[0]);
                self.v09.server.log.push(text);
                Ok(Some(None))
            }
            // header_operations.py:209-236 server settings: recorded literal
            // values, getters read the same ServerState fields.
            "server_get_add_to_game_servers_list" | "server_get_anti_cheat"
            | "server_get_changing_game_type_allowed" | "server_get_combat_speed"
            | "server_get_control_block_dir" | "server_get_friendly_fire"
            | "server_get_friendly_fire_damage_friend_ratio"
            | "server_get_friendly_fire_damage_self_ratio" | "server_get_ghost_mode"
            | "server_get_max_num_players" | "server_get_melee_friendly_fire"
            | "server_get_renaming_server_allowed" => {
                require_arity(op, 1)?;
                let s = &self.v09.server;
                let v = match name {
                    "server_get_add_to_game_servers_list" => s.add_to_game_servers_list,
                    "server_get_anti_cheat" => s.anti_cheat,
                    "server_get_changing_game_type_allowed" => s.changing_game_type_allowed,
                    "server_get_combat_speed" => s.combat_speed,
                    "server_get_control_block_dir" => s.control_block_dir,
                    "server_get_friendly_fire" => s.friendly_fire,
                    "server_get_friendly_fire_damage_friend_ratio" => s.damage_friend_ratio,
                    "server_get_friendly_fire_damage_self_ratio" => s.damage_self_ratio,
                    "server_get_ghost_mode" => s.ghost_mode,
                    "server_get_max_num_players" => s.max_num_players,
                    "server_get_melee_friendly_fire" => s.melee_friendly_fire,
                    _ => s.renaming_server_allowed,
                };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "server_set_add_to_game_servers_list" | "server_set_anti_cheat"
            | "server_set_combat_speed" | "server_set_control_block_dir"
            | "server_set_friendly_fire" | "server_set_friendly_fire_damage_friend_ratio"
            | "server_set_friendly_fire_damage_self_ratio" | "server_set_ghost_mode"
            | "server_set_max_num_players" | "server_set_melee_friendly_fire" => {
                require_arity(op, 1)?;
                let v = self.read_val(locals, &op.args[0]);
                let s = &mut self.v09.server;
                match name {
                    "server_set_add_to_game_servers_list" => s.add_to_game_servers_list = v,
                    "server_set_anti_cheat" => s.anti_cheat = v,
                    "server_set_combat_speed" => s.combat_speed = v,
                    "server_set_control_block_dir" => s.control_block_dir = v,
                    "server_set_friendly_fire" => s.friendly_fire = v,
                    "server_set_friendly_fire_damage_friend_ratio" => s.damage_friend_ratio = v,
                    "server_set_friendly_fire_damage_self_ratio" => s.damage_self_ratio = v,
                    "server_set_ghost_mode" => s.ghost_mode = v,
                    "server_set_max_num_players" => s.max_num_players = v,
                    _ => s.melee_friendly_fire = v,
                }
                Ok(Some(None))
            }
            "server_set_name" | "server_set_password" | "server_set_welcome_message" => {
                require_arity(op, 1)?;
                let text = self.text_operand(&op.args[0]);
                match name {
                    "server_set_name" => self.server_name = text,
                    "server_set_password" => self.server_password = text,
                    _ => self.welcome_message = text,
                }
                Ok(Some(None))
            }
            "store_normalized_team_count" => {
                require_arity(op, 2)?;
                let team = self.read_val(locals, &op.args[1]);
                let count = self
                    .agents
                    .iter()
                    .filter(|&&ag| {
                        let st = self.agent_state(ag);
                        st.active && st.alive && !st.is_horse && st.team == team
                    })
                    .count() as i64;
                self.write_val(locals, &op.args[0], count, name)?;
                Ok(Some(None))
            }
            "store_remaining_team_no" => {
                require_arity(op, 1)?;
                let v = self.active_team_ids().first().copied().unwrap_or(0);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "team_get_bot_death_count" | "team_get_bot_kill_count" | "team_get_faction"
            | "team_get_kill_count" | "team_get_leader" | "team_get_score" => {
                require_arity(op, 2)?;
                let team = self.read_val(locals, &op.args[1]);
                let v = match name {
                    "team_get_bot_death_count" => self.v09.team_bot_deaths.get(&team).copied(),
                    "team_get_bot_kill_count" => self.v09.team_bot_kills.get(&team).copied(),
                    "team_get_faction" => self.v09.team_factions.get(&team).copied(),
                    "team_get_kill_count" => self.v09.team_scores.get(&team).copied(),
                    "team_get_leader" => self.v09.team_leaders.get(&team).copied(),
                    _ => self.v09.team_scores.get(&team).copied(),
                }
                .unwrap_or(0);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "team_set_bot_death_count" | "team_set_bot_kill_count" | "team_set_faction"
            | "team_set_leader" | "team_set_score" => {
                require_arity(op, 2)?;
                let team = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                match name {
                    "team_set_bot_death_count" => self.v09.team_bot_deaths.insert(team, value),
                    "team_set_bot_kill_count" => self.v09.team_bot_kills.insert(team, value),
                    "team_set_faction" => self.v09.team_factions.insert(team, value),
                    "team_set_leader" => self.v09.team_leaders.insert(team, value),
                    _ => self.v09.team_scores.insert(team, value),
                };
                Ok(Some(None))
            }
            "team_get_gap_distance" | "team_get_hold_fire_order" | "team_get_movement_order"
            | "team_get_riding_order" | "team_get_weapon_usage_order" => {
                require_arity(op, 3)?;
                let team = self.read_val(locals, &op.args[1]);
                let sub = self.read_val(locals, &op.args[2]);
                let order = self.team_order_snapshot(team, sub);
                let v = match name {
                    "team_get_gap_distance" => order.gap_distance,
                    "team_get_hold_fire_order" => order.hold_fire,
                    "team_get_movement_order" => order.movement_order,
                    "team_get_riding_order" => order.riding_order,
                    _ => order.weapon_usage_order,
                };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "team_get_order_position" => {
                require_arity(op, 3)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let team = self.read_val(locals, &op.args[1]);
                let sub = self.read_val(locals, &op.args[2]);
                self.positions[p] = self.team_order_snapshot(team, sub).position;
                Ok(Some(None))
            }
            "team_get_slot" => {
                require_arity(op, 3)?;
                let team = self.read_val(locals, &op.args[1]);
                let slot = self.read_val(locals, &op.args[2]);
                let v = self.slot(SlotSpace::Team, team, slot);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "team_set_slot" => {
                require_arity(op, 3)?;
                let team = self.read_val(locals, &op.args[0]);
                let slot = self.read_val(locals, &op.args[1]);
                let v = self.read_val(locals, &op.args[2]);
                self.set_slot(SlotSpace::Team, team, slot, v);
                Ok(Some(None))
            }
            "team_slot_eq" => {
                require_arity(op, 3)?;
                let team = self.read_val(locals, &op.args[0]);
                let slot = self.read_val(locals, &op.args[1]);
                let v = self.read_val(locals, &op.args[2]);
                Ok(Some(Some(self.slot(SlotSpace::Team, team, slot) == v)))
            }
            "team_slot_ge" => {
                require_arity(op, 3)?;
                let team = self.read_val(locals, &op.args[0]);
                let slot = self.read_val(locals, &op.args[1]);
                let v = self.read_val(locals, &op.args[2]);
                Ok(Some(Some(self.slot(SlotSpace::Team, team, slot) >= v)))
            }
            "team_give_order" => {
                require_arity(op, 3)?;
                let team = self.read_val(locals, &op.args[0]);
                let sub = self.read_val(locals, &op.args[1]);
                let order_id = self.read_val(locals, &op.args[2]);
                self.v09.team_orders.entry((team, sub)).or_default().order_id = order_id;
                Ok(Some(None))
            }
            "team_set_order_listener" => {
                require_arity(op, 3)?;
                let team = self.read_val(locals, &op.args[0]);
                let sub = self.read_val(locals, &op.args[1]);
                let value = self.read_val(locals, &op.args[2]);
                if sub < 0 {
                    self.v09.team_order_listeners.retain(|&(t, _)| t != team);
                } else if value != 0 {
                    self.v09.team_order_listeners.insert((team, sub));
                } else {
                    self.v09.team_order_listeners.remove(&(team, sub));
                }
                Ok(Some(None))
            }
            "team_set_order_position" => {
                require_arity(op, 3)?;
                let team = self.read_val(locals, &op.args[0]);
                let sub = self.read_val(locals, &op.args[1]);
                let p = self.read_pos_reg(locals, &op.args[2], name)?;
                let pos = self.positions[p];
                self.v09.team_orders.entry((team, sub)).or_default().position = pos;
                Ok(Some(None))
            }
            "team_set_relation" => {
                require_arity(op, 3)?;
                let a = self.read_val(locals, &op.args[0]);
                let b = self.read_val(locals, &op.args[1]);
                let v = self.read_val(locals, &op.args[2]);
                self.v09.team_relations.insert((a, b), v);
                self.v09.team_relations.insert((b, a), v);
                Ok(Some(None))
            }
            "teams_are_enemies" => {
                require_arity(op, 2)?;
                let a = self.read_val(locals, &op.args[0]);
                let b = self.read_val(locals, &op.args[1]);
                let enemies = a != b && self.v09.team_relations.get(&(a, b)).copied().unwrap_or(0) == -1;
                Ok(Some(Some(enemies)))
            }
            "start_multiplayer_mission" => {
                require_arity(op, 3)?;
                let template = self.read_val(locals, &op.args[0]);
                let scene = self.read_val(locals, &op.args[1]);
                let manual = self.read_val(locals, &op.args[2]) != 0;
                self.current_scene = Some(scene);
                self.jump_mission_template = Some(template);
                self.v09.mp_last_mission = Some((template, scene, manual));
                Ok(Some(None))
            }

            // ============ Options / settings / flags (13.4) ============
            "allow_ironman" => {
                require_arity(op, 1)?;
                self.v09.options.ironman_allowed = self.read_val(locals, &op.args[0]);
                Ok(Some(None))
            }
            "auto_save" => {
                require_arity(op, 0)?;
                self.v09.options.auto_save_calls = self.v09.options.auto_save_calls.saturating_add(1);
                Ok(Some(None))
            }
            "auto_set_meta_mission_at_end_commited" => {
                require_arity(op, 0)?;
                self.v09.options.auto_set_meta_mission_committed = true;
                Ok(Some(None))
            }
            "game_get_reduce_campaign_ai" => {
                require_arity(op, 1)?;
                let v = self.v09.options.reduce_campaign_ai;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "game_in_multiplayer_mode" => {
                require_arity(op, 0)?;
                Ok(Some(Some(self.v09.options.in_multiplayer_mode)))
            }
            "get_average_game_difficulty" => {
                require_arity(op, 1)?;
                let v = self.v09.options.average_game_difficulty;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "in_meta_mission" => {
                require_arity(op, 0)?;
                Ok(Some(Some(self.v09.options.meta_mission)))
            }
            "is_edit_mode_enabled" => {
                require_arity(op, 0)?;
                Ok(Some(Some(self.v09.options.edit_mode_enabled)))
            }
            "is_trial_version" => {
                require_arity(op, 0)?;
                Ok(Some(Some(self.v09.options.trial_version)))
            }
            "options_get_battle_size" | "options_get_campaign_ai" | "options_get_combat_ai"
            | "options_get_combat_speed" | "options_get_damage_to_friends"
            | "options_get_damage_to_player" => {
                require_arity(op, 1)?;
                let o = &self.v09.options;
                let v = match name {
                    "options_get_battle_size" => o.battle_size,
                    "options_get_campaign_ai" => o.campaign_ai,
                    "options_get_combat_ai" => o.combat_ai,
                    "options_get_combat_speed" => o.combat_speed,
                    "options_get_damage_to_friends" => o.damage_to_friends,
                    _ => o.damage_to_player,
                };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "options_set_battle_size" | "options_set_campaign_ai" | "options_set_combat_ai"
            | "options_set_combat_speed" | "options_set_damage_to_friends"
            | "options_set_damage_to_player" => {
                require_arity(op, 1)?;
                let v = self.read_val(locals, &op.args[0]);
                let o = &mut self.v09.options;
                match name {
                    "options_set_battle_size" => o.battle_size = v,
                    "options_set_campaign_ai" => o.campaign_ai = v,
                    "options_set_combat_ai" => o.combat_ai = v,
                    "options_set_combat_speed" => o.combat_speed = v,
                    "options_set_damage_to_friends" => o.damage_to_friends = v,
                    _ => o.damage_to_player = v,
                }
                Ok(Some(None))
            }
            // ============ Map / math / core helpers (11 & 12) ============
            // header_operations.py:47 (map_free): condition; the sim has no map
            // screen graph, so "free" is read as no active encounter (guess).
            "map_free" => {
                require_arity(op, 0)?;
                Ok(Some(Some(!self.v09.encounter_active)))
            }
            // header_operations.py:671-673 (map_get_*_position_around_position):
            // seeded RNG offset around the source position. Radius unit is
            // unstated in the kit; treated as fixed-point meters (guess) and
            // the land/water terrain filters are not modeled (same offset for
            // all three; guess).
            "map_get_land_position_around_position" | "map_get_water_position_around_position"
            | "map_get_random_position_around_position" => {
                require_arity(op, 3)?;
                let dest_p = self.read_pos_reg(locals, &op.args[0], name)?;
                let src_p = self.read_pos_reg(locals, &op.args[1], name)?;
                let radius = self.read_val(locals, &op.args[2]);
                if radius < 0 {
                    return Err(SimError::InvalidValue { op: name.to_owned(), arg: "radius", value: radius });
                }
                if self.fixed_point_multiplier == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                let src = self.positions[src_p];
                let radius_um = ((radius as i128 * 1_000_000) / self.fixed_point_multiplier as i128)
                    .clamp(0, i64::MAX as i128) as i64;
                let a = self.next_rand_u64();
                let b = self.next_rand_u64();
                let angle = (a % 360) as f64 * std::f64::consts::PI / 180.0;
                let dist = if radius_um == 0 { 0 } else { (b % (radius_um as u64 + 1)) as i64 };
                let dx = (angle.cos() * dist as f64).round() as i64;
                let dy = (angle.sin() * dist as f64).round() as i64;
                self.positions[dest_p] = Pos {
                    x_um: src.x_um.wrapping_add(dx),
                    y_um: src.y_um.wrapping_add(dy),
                    z_um: src.z_um,
                    rot_z_deg: src.rot_z_deg,
                };
                Ok(Some(None))
            }
            // header_operations.py:1193 (shuffle_range,<reg_no>,<reg_no>):
            // Fisher-Yates shuffle over regs[a..=b] with the seeded stream.
            "shuffle_range" => {
                require_arity(op, 2)?;
                let a = self.read_val(locals, &op.args[0]);
                let b = self.read_val(locals, &op.args[1]);
                if !(0..=127).contains(&a) {
                    return Err(SimError::InvalidValue { op: name.to_owned(), arg: "reg_no", value: a });
                }
                if !(0..=127).contains(&b) {
                    return Err(SimError::InvalidValue { op: name.to_owned(), arg: "reg_no", value: b });
                }
                if b < a {
                    return Err(SimError::InvalidRange { op: name.to_owned(), low: a, high: b });
                }
                let (lo, hi) = (a as usize, b as usize);
                let mut i = hi;
                while i > lo {
                    let span = (i - lo + 1) as u64;
                    let j = lo + (self.next_rand_u64() % span) as usize;
                    self.regs.swap(i, j);
                    i -= 1;
                }
                Ok(Some(None))
            }
            // header_operations.py:1181-1182 (store_sqrt / store_pow): fixed
            // point values scaled by the current multiplier. The header comment
            // on store_pow wrongly says square root; the op is a^b.
            "store_sqrt" => {
                require_arity(op, 2)?;
                let m = self.fixed_point_multiplier;
                if m == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                let v = self.read_val(locals, &op.args[1]);
                if v < 0 {
                    return Err(SimError::InvalidValue { op: name.to_owned(), arg: "value", value: v });
                }
                let x = v as f64 / m as f64;
                let r = (x.sqrt() * m as f64).round() as i64;
                self.write_val(locals, &op.args[0], r, name)?;
                Ok(Some(None))
            }
            "store_pow" => {
                require_arity(op, 3)?;
                let m = self.fixed_point_multiplier;
                if m == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                let a = self.read_val(locals, &op.args[1]);
                let b = self.read_val(locals, &op.args[2]);
                let r = (a as f64 / m as f64).powf(b as f64 / m as f64) * m as f64;
                if !r.is_finite() || r < i64::MIN as f64 || r > i64::MAX as f64 {
                    return Err(SimError::InvalidValue { op: name.to_owned(), arg: "value", value: a });
                }
                self.write_val(locals, &op.args[0], r.round() as i64, name)?;
                Ok(Some(None))
            }
            // header_operations.py:1111-1112 (store_trigger_param_2 / _3)
            "store_trigger_param_2" | "store_trigger_param_3" => {
                require_arity(op, 1)?;
                let idx = if name == "store_trigger_param_2" { 1 } else { 2 };
                let v = self.trigger_params.get(idx).copied().unwrap_or(0);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }

            // ============ Sound / music (13.6) ============
            // header_operations.py:290-298: audio is never played; calls are
            // recorded and each played sound allocates the next channel number
            // (guess; the kit only names the last-used-channel getter).
            "music_set_culture" => {
                require_arity(op, 1)?;
                self.v09.music_culture = self.read_val(locals, &op.args[0]);
                Ok(Some(None))
            }
            "music_set_situation" => {
                require_arity(op, 1)?;
                self.v09.music_situation = self.read_val(locals, &op.args[0]);
                Ok(Some(None))
            }
            "play_cue_track" => {
                require_arity(op, 1)?;
                let id = self.read_val(locals, &op.args[0]);
                self.v09.cue_track = id;
                self.v09.sound_dispatches.push((name.to_owned(), id, 0, None));
                Ok(Some(None))
            }
            "play_sound" => {
                require_arity_range(op, 1, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let options = op.args.get(1).map(|a| self.read_val(locals, a)).unwrap_or(0);
                let ch = if self.v09.next_sound_channel <= 0 { 1 } else { self.v09.next_sound_channel };
                self.v09.next_sound_channel = ch.wrapping_add(1).max(1);
                self.v09.last_sound_channel = ch;
                self.v09.sound_dispatches.push((name.to_owned(), id, options, None));
                Ok(Some(None))
            }
            "play_sound_at_position" => {
                require_arity_range(op, 2, 3)?;
                let id = self.read_val(locals, &op.args[0]);
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let pos = self.positions[p];
                let options = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0);
                let ch = if self.v09.next_sound_channel <= 0 { 1 } else { self.v09.next_sound_channel };
                self.v09.next_sound_channel = ch.wrapping_add(1).max(1);
                self.v09.last_sound_channel = ch;
                self.v09.sound_dispatches.push((name.to_owned(), id, options, Some(pos)));
                Ok(Some(None))
            }
            "play_track" => {
                require_arity_range(op, 1, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let options = op.args.get(1).map(|a| self.read_val(locals, a)).unwrap_or(0);
                self.v09.track = id;
                self.v09.track_options = options;
                self.v09.sound_dispatches.push((name.to_owned(), id, options, None));
                Ok(Some(None))
            }
            "stop_all_sounds" => {
                require_arity_range(op, 0, 1)?;
                let options = op.args.first().map(|a| self.read_val(locals, a)).unwrap_or(0);
                self.v09.stop_all_sounds_calls = self.v09.stop_all_sounds_calls.saturating_add(1);
                self.v09.sound_dispatches.push((name.to_owned(), options, 0, None));
                Ok(Some(None))
            }
            "stop_sound_channel" => {
                require_arity(op, 1)?;
                let ch = self.read_val(locals, &op.args[0]);
                self.v09.stopped_sound_channels.push(ch);
                self.v09.sound_dispatches.push((name.to_owned(), ch, 0, None));
                Ok(Some(None))
            }
            "store_last_sound_channel" => {
                require_arity(op, 1)?;
                let v = self.v09.last_sound_channel;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }

            // ======== Graphics / light / shader / particles (13.7) ========
            "add_point_light" | "add_point_light_to_entity" => {
                require_arity_range(op, 0, 2)?;
                let magnitude = op.args.first().map(|a| self.read_val(locals, a)).unwrap_or(0);
                let interval = op.args.get(1).map(|a| self.read_val(locals, a)).unwrap_or(0);
                if !(0..=100).contains(&magnitude) {
                    return Err(SimError::InvalidValue {
                        op: name.to_owned(),
                        arg: "flicker_magnitude",
                        value: magnitude,
                    });
                }
                if name == "add_point_light" {
                    self.v09.point_lights.push((magnitude, interval));
                } else {
                    self.v09.point_lights_to_entity.push((magnitude, interval));
                }
                Ok(Some(None))
            }
            "get_global_cloud_amount" | "get_global_haze_amount" => {
                require_arity(op, 1)?;
                let v = if name == "get_global_cloud_amount" {
                    self.v09.cloud_amount
                } else {
                    self.v09.haze_amount
                };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "get_startup_ambient_light" | "get_startup_ground_ambient_light"
            | "get_startup_sun_light" => {
                require_arity(op, 1)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let (r, g, b) = match name {
                    "get_startup_ambient_light" => self.v09.ambient_light,
                    "get_startup_ground_ambient_light" => self.v09.ground_ambient_light,
                    _ => self.v09.sun_light,
                };
                self.positions[p] = Pos { x_um: r, y_um: g, z_um: b, rot_z_deg: 0 };
                Ok(Some(None))
            }
            "set_startup_ambient_light" | "set_startup_ground_ambient_light"
            | "set_startup_sun_light" => {
                require_arity(op, 3)?;
                let r = self.read_val(locals, &op.args[0]);
                let g = self.read_val(locals, &op.args[1]);
                let b = self.read_val(locals, &op.args[2]);
                match name {
                    "set_startup_ambient_light" => self.v09.ambient_light = (r, g, b),
                    "set_startup_ground_ambient_light" => self.v09.ground_ambient_light = (r, g, b),
                    _ => self.v09.sun_light = (r, g, b),
                }
                Ok(Some(None))
            }
            "particle_system_add_new" => {
                require_arity_range(op, 1, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let pos = match op.args.get(1) {
                    Some(a) => {
                        let p = self.read_pos_reg(locals, a, name)?;
                        Some(self.positions[p])
                    }
                    None => None,
                };
                self.v09.particle_systems_added.push((id, pos));
                Ok(Some(None))
            }
            "particle_system_burst" | "particle_system_burst_no_sync" => {
                require_arity_range(op, 2, 3)?;
                let id = self.read_val(locals, &op.args[0]);
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let pos = self.positions[p];
                let strength = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0);
                self.v09.particle_bursts.push((id, pos, strength, name == "particle_system_burst_no_sync"));
                Ok(Some(None))
            }
            "particle_system_emit" => {
                // Native calls the two-argument form (module_scene_props.py:290).
                require_arity_range(op, 2, 3)?;
                let id = self.read_val(locals, &op.args[0]);
                let count = self.read_val(locals, &op.args[1]);
                let period = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0);
                self.v09.particle_emits.push((id, count, period));
                Ok(Some(None))
            }
            "rebuild_shadow_map" => {
                require_arity(op, 0)?;
                self.v09.shadow_rebuild_calls = self.v09.shadow_rebuild_calls.saturating_add(1);
                Ok(Some(None))
            }
            "set_fog_distance" => {
                require_arity_range(op, 1, 2)?;
                self.v09.fog_distance = self.read_val(locals, &op.args[0]);
                if let Some(a) = op.args.get(1) {
                    self.v09.fog_color = self.read_val(locals, a);
                }
                Ok(Some(None))
            }
            "set_global_cloud_amount" | "set_global_haze_amount" => {
                require_arity(op, 1)?;
                let v = self.read_val(locals, &op.args[0]).clamp(0, 100);
                if name == "set_global_cloud_amount" {
                    self.v09.cloud_amount = v;
                } else {
                    self.v09.haze_amount = v;
                }
                Ok(Some(None))
            }
            "set_postfx" => {
                // header_operations.py:1350 has no documented parameters (d, ac:d).
                require_arity_range(op, 0, 16)?;
                self.v09.postfx_calls = self.v09.postfx_calls.saturating_add(1);
                Ok(Some(None))
            }
            "set_rain" => {
                require_arity(op, 2)?;
                self.v09.rain_type = self.read_val(locals, &op.args[0]);
                self.v09.rain_strength = self.read_val(locals, &op.args[1]);
                Ok(Some(None))
            }
            "set_river_shader_to_mud" => {
                require_arity(op, 0)?;
                self.v09.river_mud = true;
                Ok(Some(None))
            }
            "set_shader_param_int" => {
                require_arity(op, 2)?;
                let pname = self.text_operand(&op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                self.v09.shader_ints.insert(pname, value);
                Ok(Some(None))
            }
            "set_shader_param_float" => {
                require_arity(op, 2)?;
                let pname = self.text_operand(&op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                self.v09.shader_floats.insert(pname, value);
                Ok(Some(None))
            }
            "set_shader_param_float4" => {
                require_arity(op, 5)?;
                let pname = self.text_operand(&op.args[0]);
                let vals = [
                    self.read_val(locals, &op.args[1]),
                    self.read_val(locals, &op.args[2]),
                    self.read_val(locals, &op.args[3]),
                    self.read_val(locals, &op.args[4]),
                ];
                self.v09.shader_float4s.insert(pname, vals);
                Ok(Some(None))
            }
            "set_shader_param_float4x4" => {
                require_arity(op, 13)?;
                let pname = self.text_operand(&op.args[0]);
                let mut vals = [0i64; 12];
                for (i, slot) in vals.iter_mut().enumerate() {
                    *slot = self.read_val(locals, &op.args[i + 1]);
                }
                self.v09.shader_float4x4s.insert(pname, vals);
                Ok(Some(None))
            }
            "set_skybox" => {
                require_arity(op, 2)?;
                let a = self.read_val(locals, &op.args[0]);
                let b = self.read_val(locals, &op.args[1]);
                self.v09.skybox = (a, b);
                Ok(Some(None))
            }

            // ============ Scene-prop deform / material (13.8) ============
            "prop_instance_deform_to_time" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                let start_ms = self.mission_clock_ms;
                self.prop_entry(id).deform = Some(PropDeform {
                    mode: "to_time".to_owned(),
                    value,
                    start_ms,
                    ..Default::default()
                });
                Ok(Some(None))
            }
            "prop_instance_deform_in_range" | "prop_instance_deform_in_cycle_loop" => {
                require_arity(op, 4)?;
                let id = self.read_val(locals, &op.args[0]);
                let start_frame = self.read_val(locals, &op.args[1]);
                let end_frame = self.read_val(locals, &op.args[2]);
                let duration_ms = self.read_val(locals, &op.args[3]);
                if duration_ms < 0 {
                    return Err(SimError::InvalidValue {
                        op: name.to_owned(),
                        arg: "duration",
                        value: duration_ms,
                    });
                }
                let start_ms = self.mission_clock_ms;
                self.prop_entry(id).deform = Some(PropDeform {
                    mode: if name == "prop_instance_deform_in_range" {
                        "range".to_owned()
                    } else {
                        "cycle_loop".to_owned()
                    },
                    start_frame,
                    end_frame,
                    duration_ms,
                    start_ms,
                    value: 0,
                });
                Ok(Some(None))
            }
            "prop_instance_get_current_deform_frame" | "prop_instance_get_current_deform_progress" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[1]);
                let (frame, progress) = self.prop_deform_state(id);
                let v = if name == "prop_instance_get_current_deform_frame" { frame } else { progress };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "prop_instance_intersects_with_prop_instance" => {
                require_arity(op, 2)?;
                let a = self.read_val(locals, &op.args[0]);
                let b = self.read_val(locals, &op.args[1]);
                // Physics bodies are not modeled (kit: polygon pairs cannot be
                // checked); deterministic guess: a prop intersects itself and
                // the -1 "all props" form hits any existing prop.
                let hit = if b == -1 { self.prop_instances.contains_key(&a) } else { a == b && self.prop_instances.contains_key(&a) };
                Ok(Some(Some(hit)))
            }
            "prop_instance_set_material" => {
                require_arity(op, 3)?;
                let id = self.read_val(locals, &op.args[0]);
                let sub_mesh = self.read_val(locals, &op.args[1]);
                let sreg = self.read_str_reg(locals, &op.args[2], name)?;
                let material = self.strings[sreg].clone();
                self.prop_entry(id).materials.insert(sub_mesh, material);
                Ok(Some(None))
            }

            // ======== Positions / geometry / physics / time (13.5) ========
            "cast_ray" => {
                require_arity_range(op, 3, 4)?;
                let hit_p = self.read_pos_reg(locals, &op.args[1], name)?;
                let ray_p = self.read_pos_reg(locals, &op.args[2], name)?;
                let _ = self.positions[hit_p];
                let _ = self.positions[ray_p];
                if let Some(a) = op.args.get(3) {
                    let len = self.read_val(locals, a);
                    if len < 0 {
                        return Err(SimError::InvalidValue { op: name.to_owned(), arg: "ray_length", value: len });
                    }
                }
                // Scene physics bodies are not modeled; deterministic guess:
                // no body is hit, so the condition fails and outputs stay put.
                Ok(Some(Some(false)))
            }
            "get_angle_between_positions" => {
                require_arity(op, 3)?;
                let p1 = self.read_pos_reg(locals, &op.args[1], name)?;
                let p2 = self.read_pos_reg(locals, &op.args[2], name)?;
                if self.fixed_point_multiplier == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                let dx = (self.positions[p2].x_um - self.positions[p1].x_um) as f64;
                let dy = (self.positions[p2].y_um - self.positions[p1].y_um) as f64;
                let deg = dy.atan2(dx).to_degrees();
                let v = (deg * self.fixed_point_multiplier as f64).round() as i64;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "get_distance_between_positions_in_meters" => {
                require_arity(op, 3)?;
                let p1 = self.read_pos_reg(locals, &op.args[1], name)?;
                let p2 = self.read_pos_reg(locals, &op.args[2], name)?;
                let dist = pos_distance_um(&self.positions[p1], &self.positions[p2]);
                let v = (dist / 1_000_000.0).round() as i64;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "get_level_boundary" => {
                require_arity(op, 2)?;
                let level = self.read_val(locals, &op.args[1]);
                let v = self.v09.level_boundaries.get(&level).copied().unwrap_or(0);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "get_operation_set_version" => {
                require_arity(op, 1)?;
                let v = self.v09.operation_set_version;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "get_scene_boundaries" => {
                require_arity(op, 2)?;
                let min_p = self.read_pos_reg(locals, &op.args[0], name)?;
                let max_p = self.read_pos_reg(locals, &op.args[1], name)?;
                self.positions[min_p] = self.v09.scene_min;
                self.positions[max_p] = self.v09.scene_max;
                Ok(Some(None))
            }
            "get_sq_distance_between_position_heights" => {
                require_arity(op, 3)?;
                let p1 = self.read_pos_reg(locals, &op.args[1], name)?;
                let p2 = self.read_pos_reg(locals, &op.args[2], name)?;
                let dz_cm = (self.positions[p1].z_um - self.positions[p2].z_um) as f64 / 10_000.0;
                let v = (dz_cm * dz_cm).round() as i64;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "get_sq_distance_between_positions" => {
                require_arity(op, 3)?;
                let p1 = self.read_pos_reg(locals, &op.args[1], name)?;
                let p2 = self.read_pos_reg(locals, &op.args[2], name)?;
                let cm = pos_distance_um(&self.positions[p1], &self.positions[p2]) / 10_000.0;
                let v = (cm * cm).round() as i64;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "get_sq_distance_between_positions_in_meters" => {
                require_arity(op, 3)?;
                let p1 = self.read_pos_reg(locals, &op.args[1], name)?;
                let p2 = self.read_pos_reg(locals, &op.args[2], name)?;
                let m = pos_distance_um(&self.positions[p1], &self.positions[p2]) / 1_000_000.0;
                let v = (m * m).round() as i64;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "get_trigger_object_position" => {
                require_arity(op, 1)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                self.positions[p] = self.v09.trigger_object_position;
                Ok(Some(None))
            }
            "is_currently_night" => {
                require_arity(op, 0)?;
                // Night window guess: 20:00..06:00 campaign clock hour.
                let night = !(6..20).contains(&self.time_of_day);
                Ok(Some(Some(night)))
            }
            "position_get_distance_to_ground_level" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let dz_um = (self.positions[p].z_um - self.v09.ground_z_um).abs();
                // Distance unit not stated; centimeters like get_distance_between_positions (guess).
                let v = (dz_um as f64 / 10_000.0).round() as i64;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "position_get_distance_to_terrain" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let dz_um = (self.positions[p].z_um - self.v09.ground_z_um).abs();
                let v = um_to_fp(dz_um, self.fixed_point_multiplier);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "position_has_line_of_sight_to_position" => {
                require_arity(op, 2)?;
                let _ = self.read_pos_reg(locals, &op.args[0], name)?;
                let _ = self.read_pos_reg(locals, &op.args[1], name)?;
                Ok(Some(Some(self.v09.line_of_sight_clear)))
            }
            "position_is_behind_position" => {
                require_arity(op, 2)?;
                let p1 = self.read_pos_reg(locals, &op.args[0], name)?;
                let p2 = self.read_pos_reg(locals, &op.args[1], name)?;
                // Guess: p1 is behind p2 when the p2->p1 vector has a negative
                // dot product with p2's recorded yaw forward vector.
                let a = self.positions[p1];
                let b = self.positions[p2];
                let dx = (a.x_um - b.x_um) as f64;
                let dy = (a.y_um - b.y_um) as f64;
                let rad = (b.rot_z_deg as f64).to_radians();
                let dot = dx * rad.cos() + dy * rad.sin();
                Ok(Some(Some(dot < 0.0)))
            }
            "position_set_z_to_ground_level" => {
                require_arity(op, 1)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                self.positions[p].z_um = self.v09.ground_z_um;
                Ok(Some(None))
            }
            "rest_for_hours" | "rest_for_hours_interactive" => {
                require_arity_range(op, 1, 3)?;
                let period = self.read_val(locals, &op.args[0]);
                let speed = op.args.get(1).map(|a| self.read_val(locals, a)).unwrap_or(0);
                let remain = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0);
                // `uw play` lets the hours pass itself, so the triggers of those hours run.
                if self.host.is_none() {
                    self.advance_game_hours(period);
                }
                self.v09.rest_calls.push((name.to_owned(), period, speed, remain));
                Ok(Some(None))
            }
            "set_physics_delta_time" => {
                require_arity(op, 1)?;
                self.v09.physics_delta_time_fp = self.read_val(locals, &op.args[0]);
                Ok(Some(None))
            }
            "set_position_delta" => {
                require_arity(op, 3)?;
                let x = self.read_val(locals, &op.args[0]);
                let y = self.read_val(locals, &op.args[1]);
                let z = self.read_val(locals, &op.args[2]);
                self.v09.position_delta = (x, y, z);
                Ok(Some(None))
            }
            "store_current_scene" => {
                require_arity(op, 1)?;
                let v = self.current_scene.unwrap_or(-1);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }

            // ============ Spawn / battle / scene visitors (13.9) ============
            "add_missile" => {
                require_arity(op, 7)?;
                let agent = self.read_val(locals, &op.args[0]);
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let position = self.positions[p];
                let speed_fp = self.read_val(locals, &op.args[2]);
                let weapon_item = self.read_val(locals, &op.args[3]);
                let weapon_modifier = self.read_val(locals, &op.args[4]);
                let missile_item = self.read_val(locals, &op.args[5]);
                let missile_modifier = self.read_val(locals, &op.args[6]);
                self.v09.missiles.push(MissileRecord {
                    agent,
                    position,
                    speed_fp,
                    weapon_item,
                    weapon_modifier,
                    missile_item,
                    missile_modifier,
                });
                Ok(Some(None))
            }
            "add_reinforcements_to_entry" => {
                require_arity(op, 2)?;
                let entry = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                let slot = self.v09.reinforcements.entry(entry).or_insert(0);
                *slot = slot.wrapping_add(value);
                Ok(Some(None))
            }
            "add_troop_to_site" => {
                require_arity(op, 3)?;
                let troop = self.read_val(locals, &op.args[0]);
                let scene = self.read_val(locals, &op.args[1]);
                let entry = self.read_val(locals, &op.args[2]);
                self.v09.site_troops.push((troop, scene, entry));
                Ok(Some(None))
            }
            "add_visitors_to_current_scene" => {
                require_arity(op, 5)?;
                let entry = self.read_val(locals, &op.args[0]);
                let troop = self.read_val(locals, &op.args[1]);
                let number = self.read_val(locals, &op.args[2]);
                let team = self.read_val(locals, &op.args[3]);
                let group = self.read_val(locals, &op.args[4]);
                let rec = self.v09.visitor_placements.entry(entry).or_insert((troop, 0, team, group));
                if rec.0 == troop {
                    rec.1 = rec.1.wrapping_add(number);
                } else {
                    *rec = (troop, number, team, group);
                }
                Ok(Some(None))
            }
            "ai_mesh_face_group_show_hide" => {
                require_arity(op, 2)?;
                let group = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]) != 0;
                self.v09.ai_mesh_face_groups.insert(group, value);
                Ok(Some(None))
            }
            "all_enemies_defeated" => {
                require_arity(op, 0)?;
                let enemies = self.agents.iter().any(|&ag| {
                    let st = self.agent_state(ag);
                    st.active && st.alive && !st.is_horse && !st.ally
                });
                Ok(Some(Some(!enemies)))
            }
            "end_current_battle" => {
                require_arity(op, 0)?;
                self.v09.battle_end_calls = self.v09.battle_end_calls.saturating_add(1);
                let parties: Vec<i64> = self.party_states.keys().copied().collect();
                for p in parties {
                    self.clear_battle_pair(p);
                }
                Ok(Some(None))
            }
            "entry_point_get_position" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let entry = self.read_val(locals, &op.args[1]);
                self.positions[p] = self.v09.entry_positions.get(&entry).copied().unwrap_or_default();
                Ok(Some(None))
            }
            "entry_point_is_auto_generated" => {
                require_arity(op, 1)?;
                let entry = self.read_val(locals, &op.args[0]);
                Ok(Some(Some(self.v09.entry_auto_generated.get(&entry).copied().unwrap_or(true))))
            }
            "entry_point_set_position" => {
                require_arity(op, 2)?;
                let entry = self.read_val(locals, &op.args[0]);
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let pos = self.positions[p];
                self.v09.entry_positions.insert(entry, pos);
                self.v09.entry_auto_generated.insert(entry, false);
                Ok(Some(None))
            }
            "finish_mission" => {
                require_arity(op, 1)?;
                let delay = self.read_val(locals, &op.args[0]);
                self.v09.finish_mission_delay = Some(delay);
                self.v09.mission_finished = true;
                Ok(Some(None))
            }
            "finish_party_battle_mode" => {
                require_arity(op, 0)?;
                self.v09.party_battle_mode = false;
                Ok(Some(None))
            }
            "get_battle_advantage" => {
                require_arity(op, 1)?;
                let v = self.v09.battle_advantage;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "get_player_agent_kill_count" | "get_player_agent_own_troop_kill_count" => {
                require_arity_range(op, 1, 2)?;
                let wounded = op.args.get(1).is_some_and(|a| self.read_val(locals, a) != 0);
                let v = if name == "get_player_agent_kill_count" {
                    let agent = self.player_snapshot(0).agent_id;
                    let st = self.agent_state(agent);
                    if wounded { st.wounded_count } else { st.kill_count }
                } else if wounded {
                    self.v09.own_troop_wounded_count
                } else {
                    self.v09.own_troop_kill_count
                };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "get_player_agent_no" => {
                require_arity(op, 1)?;
                let v = self.player_snapshot(0).agent_id;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "inflict_casualties_to_party_group" => {
                require_arity(op, 3)?;
                let parent = self.read_val(locals, &op.args[0]);
                let rounds = self.read_val(locals, &op.args[1]);
                let target = self.read_val(locals, &op.args[2]);
                self.v09.casualty_inflicts.push((parent, rounds, target));
                Ok(Some(None))
            }
            "is_camera_in_first_person" => {
                require_arity(op, 0)?;
                Ok(Some(Some(self.v09.camera_first_person)))
            }
            "main_hero_fallen" => {
                require_arity(op, 0)?;
                Ok(Some(Some(self.v09.main_hero_fallen_flag)))
            }
            "remove_agent" => {
                require_arity(op, 1)?;
                let agent = self.read_val(locals, &op.args[0]);
                self.agents.retain(|&a| a != agent);
                let st = self.agent_states.entry(agent).or_default();
                st.active = false;
                st.alive = false;
                st.wounded = true;
                Ok(Some(None))
            }
            "remove_troop_from_site" => {
                require_arity(op, 2)?;
                let troop = self.read_val(locals, &op.args[0]);
                let scene = self.read_val(locals, &op.args[1]);
                self.v09.site_troops.retain(|&(t, s, _)| !(t == troop && s == scene));
                Ok(Some(None))
            }
            "replace_scene_items_with_scene_props" => {
                require_arity(op, 2)?;
                let old_item = self.read_val(locals, &op.args[0]);
                let new_prop = self.read_val(locals, &op.args[1]);
                if let Some(positions) = self.scene_item_positions.remove(&old_item) {
                    let old_handles: Vec<i64> = self
                        .scene_item_handles
                        .iter()
                        .filter(|((item, _), _)| *item == old_item)
                        .map(|(_, &h)| h)
                        .collect();
                    self.scene_item_handles.retain(|(item, _), _| *item != old_item);
                    for h in old_handles {
                        self.prop_instances.remove(&h);
                    }
                    let start = self
                        .prop_instances
                        .values()
                        .filter(|p| p.origin == PropOrigin::SceneProp && p.kind == new_prop)
                        .count() as i64;
                    for (i, pos) in positions.into_iter().enumerate() {
                        let handle = self.prop_handle(new_prop, start + i as i64);
                        let inst = self.prop_entry(handle);
                        inst.origin = PropOrigin::SceneProp;
                        inst.kind = new_prop;
                        inst.position = pos;
                        inst.starting_position = pos;
                    }
                } else {
                    self.v09.spawned_props.push(new_prop);
                }
                Ok(Some(None))
            }
            "reset_visitors" => {
                require_arity(op, 0)?;
                self.v09.visitor_placements.clear();
                self.visitors.clear();
                Ok(Some(None))
            }
            "set_battle_advantage" => {
                require_arity(op, 1)?;
                self.v09.battle_advantage = self.read_val(locals, &op.args[0]);
                Ok(Some(None))
            }
            "set_camera_follow_party" => {
                require_arity(op, 1)?;
                self.v09.camera_follow_party = self.read_val(locals, &op.args[0]);
                Ok(Some(None))
            }
            "set_camera_in_first_person" => {
                require_arity(op, 1)?;
                self.v09.camera_first_person = self.read_val(locals, &op.args[0]) != 0;
                Ok(Some(None))
            }
            "set_cheer_at_no_enemy" => {
                require_arity(op, 1)?;
                self.v09.cheer_at_no_enemy = self.read_val(locals, &op.args[0]);
                Ok(Some(None))
            }
            "set_jump_entry" => {
                require_arity(op, 1)?;
                self.v09.jump_entry = self.read_val(locals, &op.args[0]);
                Ok(Some(None))
            }
            "set_mission_result" => {
                require_arity(op, 1)?;
                self.v09.mission_result = self.read_val(locals, &op.args[0]);
                Ok(Some(None))
            }
            "set_party_battle_mode" => {
                require_arity(op, 0)?;
                self.v09.party_battle_mode = true;
                Ok(Some(None))
            }
            "set_spawn_effector_scene_prop_id" => {
                require_arity(op, 1)?;
                self.v09.spawn_effector_scene_prop_id = self.read_val(locals, &op.args[0]);
                Ok(Some(None))
            }
            "set_spawn_effector_scene_prop_kind" => {
                require_arity(op, 2)?;
                let team = self.read_val(locals, &op.args[0]);
                let kind = self.read_val(locals, &op.args[1]);
                self.v09.spawn_effector_scene_prop_kind.insert(team, kind);
                Ok(Some(None))
            }
            "set_spawn_position" => {
                require_arity(op, 1)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                self.v09.spawn_position = self.positions[p];
                Ok(Some(None))
            }
            "set_spawn_radius" => {
                require_arity(op, 1)?;
                self.v09.spawn_radius = self.read_val(locals, &op.args[0]);
                Ok(Some(None))
            }
            "set_visitors" => {
                require_arity(op, 3)?;
                let entry = self.read_val(locals, &op.args[0]);
                let troop = self.read_val(locals, &op.args[1]);
                let number = self.read_val(locals, &op.args[2]);
                self.v09.visitor_placements.insert(entry, (troop, number, 0, 0));
                Ok(Some(None))
            }
            "spawn_agent" => {
                require_arity(op, 1)?;
                let troop = self.read_val(locals, &op.args[0]);
                let id = self.spawn_agent_common(troop);
                self.regs[0] = id;
                Ok(Some(None))
            }
            "spawn_around_party" => {
                require_arity(op, 2)?;
                let source = self.read_val(locals, &op.args[0]);
                let template = self.read_val(locals, &op.args[1]);
                let new_party = self.spawn_party_id();
                let pos = self.party_position(source);
                self.party_positions.insert(new_party, pos);
                self.party_state_mut(new_party).template_id = template;
                self.host_fill_party(new_party, template);
                self.v09.spawned_parties.push((new_party, template));
                let c = self.v09.created_parties.entry(template).or_insert(0);
                *c = c.wrapping_add(1);
                self.regs[0] = new_party;
                Ok(Some(None))
            }
            "spawn_horse" => {
                require_arity_range(op, 1, 2)?;
                let item = self.read_val(locals, &op.args[0]);
                let modifier = op.args.get(1).map(|a| self.read_val(locals, a)).unwrap_or(0);
                let id = self.spawn_agent_common(0);
                let st = self.agent_state_mut(id);
                st.is_horse = true;
                st.horse_item = item;
                self.v09.spawned_horses.push((id, item, modifier));
                self.regs[0] = id;
                Ok(Some(None))
            }
            "spawn_item" | "spawn_item_without_refill" => {
                require_arity_range(op, 1, 3)?;
                let item = self.read_val(locals, &op.args[0]);
                let modifier = op.args.get(1).map(|a| self.read_val(locals, a)).unwrap_or(0);
                let seconds = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0);
                let instance_no = self.v09.next_item_instance_no;
                self.v09.next_item_instance_no = instance_no.wrapping_add(1);
                let handle = self.prop_handle(item, instance_no);
                let pos = self.v09.spawn_position;
                {
                    let inst = self.prop_entry(handle);
                    inst.origin = PropOrigin::SpawnedItem;
                    inst.kind = item;
                    inst.position = pos;
                    inst.starting_position = pos;
                    inst.prune_time = seconds;
                }
                self.v09.spawned_items.push(SpawnedItemRecord {
                    handle,
                    item,
                    modifier,
                    seconds_before_pruning: seconds,
                    without_refill: name == "spawn_item_without_refill",
                });
                Ok(Some(None))
            }
            "spawn_scene_prop" => {
                // Native also calls a two-operand form (module_mission_templates.py:8607).
                require_arity_range(op, 1, 2)?;
                let kind = self.read_val(locals, &op.args[0]);
                let instance_no = self
                    .prop_instances
                    .values()
                    .filter(|p| p.origin == PropOrigin::SceneProp && p.kind == kind)
                    .count() as i64;
                let handle = self.prop_handle(kind, instance_no);
                let pos = self.v09.spawn_position;
                {
                    let inst = self.prop_entry(handle);
                    inst.origin = PropOrigin::SceneProp;
                    inst.kind = kind;
                    inst.position = pos;
                    inst.starting_position = pos;
                }
                self.v09.spawned_props.push(handle);
                self.regs[0] = handle;
                Ok(Some(None))
            }
            "store_agent_hit_points" => {
                require_arity_range(op, 2, 3)?;
                let agent = self.read_val(locals, &op.args[1]);
                let absolute = op.args.get(2).is_some_and(|a| self.read_val(locals, a) != 0);
                let st = self.agent_state(agent);
                let v = if absolute {
                    st.hp
                } else if st.max_hp <= 0 {
                    0
                } else {
                    ((st.hp as i128 * 100) / st.max_hp as i128).clamp(0, 100) as i64
                };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_ally_count" | "store_attacker_count" | "store_defender_count"
            | "store_enemy_count" | "store_friend_count" => {
                require_arity(op, 1)?;
                let count = self
                    .agents
                    .iter()
                    .filter(|&&ag| {
                        let st = self.agent_state(ag);
                        if !(st.active && st.alive && !st.is_horse) {
                            return false;
                        }
                        match name {
                            "store_friend_count" | "store_ally_count" => st.ally,
                            "store_enemy_count" => !st.ally,
                            "store_attacker_count" => !st.defender,
                            _ => st.defender,
                        }
                    })
                    .count() as i64;
                self.write_val(locals, &op.args[0], count, name)?;
                Ok(Some(None))
            }
            "store_troop_health" => {
                require_arity_range(op, 2, 3)?;
                let troop = self.read_val(locals, &op.args[1]);
                let absolute = op.args.get(2).is_some_and(|a| self.read_val(locals, a) != 0);
                let health = self.troop_state(troop).health;
                let v = if absolute { health } else { health.clamp(0, 100) };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }

            // ====== Quests / encounters / notes / achievements (13.10) ======
            "add_faction_note_from_dialog" | "add_info_page_note_from_dialog"
            | "add_party_note_from_dialog" | "add_quest_note_from_dialog"
            | "add_troop_note_from_dialog" => {
                require_arity(op, 3)?;
                let kind = match name {
                    "add_faction_note_from_dialog" => "faction",
                    "add_info_page_note_from_dialog" => "info_page",
                    "add_party_note_from_dialog" => "party",
                    "add_quest_note_from_dialog" => "quest",
                    _ => "troop",
                };
                let ent = self.read_val(locals, &op.args[0]);
                let slot = self.read_val(locals, &op.args[1]);
                if !(0..=7).contains(&slot) {
                    return Err(SimError::InvalidValue { op: name.to_owned(), arg: "note_slot_no", value: slot });
                }
                let value = self.read_val(locals, &op.args[2]);
                self.v09.notes.insert((kind.to_owned(), ent, slot), NoteRecord { text: None, value });
                Ok(Some(None))
            }
            "add_faction_note_from_sreg" | "add_info_page_note_from_sreg"
            | "add_party_note_from_sreg" | "add_quest_note_from_sreg"
            | "add_troop_note_from_sreg" => {
                require_arity(op, 4)?;
                let kind = match name {
                    "add_faction_note_from_sreg" => "faction",
                    "add_info_page_note_from_sreg" => "info_page",
                    "add_party_note_from_sreg" => "party",
                    "add_quest_note_from_sreg" => "quest",
                    _ => "troop",
                };
                let ent = self.read_val(locals, &op.args[0]);
                let slot = self.read_val(locals, &op.args[1]);
                if !(0..=7).contains(&slot) {
                    return Err(SimError::InvalidValue { op: name.to_owned(), arg: "note_slot_no", value: slot });
                }
                let text = self.text_operand(&op.args[2]);
                let value = self.read_val(locals, &op.args[3]);
                self.v09
                    .notes
                    .insert((kind.to_owned(), ent, slot), NoteRecord { text: Some(text), value });
                Ok(Some(None))
            }
            "add_gold_as_xp" => {
                require_arity_range(op, 1, 2)?;
                let value = self.read_val(locals, &op.args[0]);
                let troop = op.args.get(1).map(|a| self.read_val(locals, a)).unwrap_or(0);
                // Conversion rate not evidenced in the kit; 1:1 guess.
                let st = self.troop_state_mut(troop);
                st.xp = st.xp.wrapping_add(value);
                Ok(Some(None))
            }
            "add_xp_as_reward" => {
                require_arity(op, 1)?;
                let value = self.read_val(locals, &op.args[0]);
                self.v09.reward_xp = self.v09.reward_xp.wrapping_add(value);
                Ok(Some(None))
            }
            "add_xp_to_troop" => {
                require_arity_range(op, 1, 2)?;
                let value = self.read_val(locals, &op.args[0]);
                let troop = op.args.get(1).map(|a| self.read_val(locals, a)).unwrap_or(0);
                let st = self.troop_state_mut(troop);
                st.xp = st.xp.wrapping_add(value);
                Ok(Some(None))
            }
            "check_quest_finished" => {
                require_arity(op, 1)?;
                let qst = self.read_val(locals, &op.args[0]);
                let finished = self.quest_concluded.contains(&qst)
                    || self.quest_succeeded.contains(&qst)
                    || self.quest_failed.contains(&qst);
                Ok(Some(Some(finished)))
            }
            "encounter_attack" => {
                require_arity(op, 0)?;
                self.v09.encounter_attack_calls = self.v09.encounter_attack_calls.saturating_add(1);
                self.v09.encounter_active = true;
                Ok(Some(None))
            }
            "encountered_party_is_attacker" => {
                require_arity(op, 0)?;
                Ok(Some(Some(self.v09.encountered_party_attacker)))
            }
            "entering_town" => {
                require_arity(op, 1)?;
                let town = self.read_val(locals, &op.args[0]);
                Ok(Some(Some(self.v09.entering_town_id == town)))
            }
            "get_achievement_stat" => {
                require_arity(op, 3)?;
                let ach = self.read_val(locals, &op.args[1]);
                let idx = self.read_val(locals, &op.args[2]);
                let v = self.v09.achievement_stats.get(&(ach, idx)).copied().unwrap_or(0);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "leave_encounter" => {
                require_arity(op, 0)?;
                self.v09.leave_encounter_calls = self.v09.leave_encounter_calls.saturating_add(1);
                self.v09.encounter_active = false;
                Ok(Some(None))
            }
            "race_completed_by_player" => {
                require_arity(op, 0)?;
                Ok(Some(Some(self.v09.race_completed)))
            }
            "set_achievement_stat" => {
                require_arity(op, 3)?;
                let ach = self.read_val(locals, &op.args[0]);
                let idx = self.read_val(locals, &op.args[1]);
                let value = self.read_val(locals, &op.args[2]);
                self.v09.achievement_stats.insert((ach, idx), value);
                Ok(Some(None))
            }
            "set_encountered_party" => {
                require_arity(op, 1)?;
                // Native passes the party variable (module_game_menus.py:14332);
                // low-confidence meaning: sets the recorded encountered party.
                let party = self.read_val(locals, &op.args[0]);
                self.v09.encountered_party = party;
                Ok(Some(None))
            }
            "setup_quest_giver" => {
                require_arity(op, 2)?;
                let quest = self.read_val(locals, &op.args[0]);
                let text = self.text_operand(&op.args[1]);
                self.v09.quest_givers.insert(quest, text);
                Ok(Some(None))
            }
            "setup_quest_text" => {
                require_arity(op, 1)?;
                let quest = self.read_val(locals, &op.args[0]);
                self.v09.quest_texts.entry(quest).or_default();
                self.v09.quest_text_setups.insert(quest);
                Ok(Some(None))
            }
            "start_encounter" => {
                require_arity(op, 1)?;
                let party = self.read_val(locals, &op.args[0]);
                self.v09.encountered_party = party;
                self.v09.encounter_active = true;
                Ok(Some(None))
            }
            "start_map_conversation" | "start_mission_conversation" => {
                require_arity(op, 1)?;
                let troop = self.read_val(locals, &op.args[0]);
                self.v09.conversation_active = true;
                self.v09.conversation_troop = troop;
                Ok(Some(None))
            }
            "store_encountered_party" => {
                require_arity(op, 1)?;
                let v = self.v09.encountered_party;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_encountered_party2" => {
                require_arity(op, 1)?;
                let v = self.v09.encountered_party2;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_partner_quest" => {
                require_arity(op, 1)?;
                let v = self.v09.partner_quest;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_partner_faction" => {
                require_arity(op, 1)?;
                let v = self.v09.partner_faction;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_quest_item" | "store_quest_troop" | "store_quest_number" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[1]);
                // Meaning is unverified (ac:d for item/troop; unused in Native):
                // deterministic guess: echo the supplied id to destination.
                self.write_val(locals, &op.args[0], id, name)?;
                Ok(Some(None))
            }
            "unlock_achievement" => {
                require_arity(op, 1)?;
                let ach = self.read_val(locals, &op.args[0]);
                self.v09.unlocked_achievements.insert(ach);
                Ok(Some(None))
            }

            // ======== Party / troop / economy helpers (13.11) ========
            "add_companion_party" => {
                require_arity(op, 1)?;
                let hero = self.read_val(locals, &op.args[0]);
                let party = self.spawn_party_id();
                self.party_leaders.insert(party, hero);
                self.roster_add(false, party, hero, 1);
                let pos = self.party_position(0);
                self.party_positions.insert(party, pos);
                Ok(Some(None))
            }
            "add_gold_to_party" => {
                require_arity(op, 2)?;
                let value = self.read_val(locals, &op.args[0]);
                let party = self.read_val(locals, &op.args[1]);
                let slot = self.v09.party_gold.entry(party).or_insert(0);
                *slot = slot.wrapping_add(value);
                Ok(Some(None))
            }
            "class_is_listening_order" => {
                require_arity(op, 2)?;
                let team = self.read_val(locals, &op.args[0]);
                let sub = self.read_val(locals, &op.args[1]);
                Ok(Some(Some(self.v09.team_order_listeners.contains(&(team, sub)))))
            }
            "class_set_name" => {
                require_arity(op, 2)?;
                let sub = self.read_val(locals, &op.args[0]);
                let text = self.text_operand(&op.args[1]);
                self.class_names.insert(sub, text);
                Ok(Some(None))
            }
            "disable_party" => {
                require_arity(op, 1)?;
                let party = self.read_val(locals, &op.args[0]);
                self.v09.party_disabled.insert(party);
                self.parties.retain(|&p| p != party);
                Ok(Some(None))
            }
            "enable_party" => {
                require_arity(op, 1)?;
                let party = self.read_val(locals, &op.args[0]);
                self.v09.party_disabled.remove(&party);
                if !self.parties.contains(&party) {
                    self.parties.push(party);
                }
                Ok(Some(None))
            }
            "distribute_party_among_party_group" => {
                require_arity(op, 2)?;
                let party = self.read_val(locals, &op.args[0]);
                let root = self.read_val(locals, &op.args[1]);
                self.v09.distributed_parties.push((party, root));
                if party != root {
                    if let Some(stacks) = self.party_member_stacks.remove(&party) {
                        for s in stacks {
                            self.roster_add(false, root, s.troop, s.count);
                        }
                    }
                    if let Some(stacks) = self.party_prisoner_stacks.remove(&party) {
                        for s in stacks {
                            self.roster_add(true, root, s.troop, s.count);
                        }
                    }
                }
                Ok(Some(None))
            }
            "heal_party" => {
                require_arity(op, 1)?;
                let party = self.read_val(locals, &op.args[0]);
                if let Some(stacks) = self.party_member_stacks.get_mut(&party) {
                    for s in stacks {
                        s.wounded = 0;
                    }
                }
                Ok(Some(None))
            }
            "hero_can_join" | "hero_can_join_as_prisoner" => {
                require_arity_range(op, 0, 1)?;
                let party = op.args.first().map(|a| self.read_val(locals, a)).unwrap_or(0);
                let companions = name == "hero_can_join";
                Ok(Some(Some(self.party_free_capacity(party, companions) >= 1)))
            }
            "main_party_has_troop" => {
                require_arity(op, 1)?;
                let troop = self.read_val(locals, &op.args[0]);
                Ok(Some(Some(self.roster_count_of(false, 0, troop) > 0)))
            }
            "remove_member_from_party" => {
                require_arity_range(op, 1, 2)?;
                let troop = self.read_val(locals, &op.args[0]);
                let party = op.args.get(1).map(|a| self.read_val(locals, a)).unwrap_or(0);
                // Name/effect from Native desertion loop: removes one member (guess).
                self.roster_remove(false, party, troop, 1);
                Ok(Some(None))
            }
            "remove_party" => {
                require_arity(op, 1)?;
                let party = self.read_val(locals, &op.args[0]);
                let template = self.party_state(party).template_id;
                if let Some(c) = self.v09.destroyed_parties.get_mut(&template) {
                    *c = c.wrapping_add(1);
                } else {
                    self.v09.destroyed_parties.insert(template, 1);
                }
                self.parties.retain(|&p| p != party);
                self.v09.party_disabled.remove(&party);
                self.party_attachments.remove(&party);
                self.party_attached_to.retain(|_, &mut host| host != party);
                self.clear_battle_pair(party);
                Ok(Some(None))
            }
            "remove_regular_prisoners" => {
                require_arity(op, 1)?;
                let party = self.read_val(locals, &op.args[0]);
                let heroes = self.hero_troops.clone();
                if let Some(stacks) = self.party_prisoner_stacks.get_mut(&party) {
                    stacks.retain(|s| heroes.contains(&s.troop));
                    if stacks.is_empty() {
                        self.party_prisoner_stacks.remove(&party);
                    }
                }
                Ok(Some(None))
            }
            "remove_troops_from_companions" | "remove_troops_from_prisoners" => {
                require_arity(op, 2)?;
                let troop = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                let prisoners = name == "remove_troops_from_prisoners";
                self.roster_remove(prisoners, 0, troop, value);
                Ok(Some(None))
            }
            "reset_item_probabilities" => {
                require_arity(op, 0)?;
                self.v09.item_probabilities.clear();
                Ok(Some(None))
            }
            "reset_price_rates" => {
                require_arity(op, 0)?;
                self.v09.price_rate_items.clear();
                self.v09.price_rate_types.clear();
                Ok(Some(None))
            }
            "set_item_probability_in_merchandise" => {
                require_arity(op, 2)?;
                let item = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                self.v09.item_probabilities.insert(item, value);
                Ok(Some(None))
            }
            "set_mercenary_source_party" => {
                require_arity(op, 1)?;
                self.v09.mercenary_source_party = self.read_val(locals, &op.args[0]);
                Ok(Some(None))
            }
            "set_merchandise_max_value" => {
                require_arity(op, 1)?;
                self.v09.merchandise_max_value = self.read_val(locals, &op.args[0]);
                Ok(Some(None))
            }
            "set_merchandise_modifier_quality" => {
                require_arity(op, 1)?;
                self.v09.merchandise_modifier_quality = self.read_val(locals, &op.args[0]);
                Ok(Some(None))
            }
            "set_party_creation_random_limits" => {
                require_arity(op, 2)?;
                let min = self.read_val(locals, &op.args[0]);
                let max = self.read_val(locals, &op.args[1]);
                for (arg, v) in [("min_value", min), ("max_value", max)] {
                    if !(0..=100).contains(&v) {
                        return Err(SimError::InvalidValue { op: name.to_owned(), arg, value: v });
                    }
                }
                if min > max {
                    return Err(SimError::InvalidRange { op: name.to_owned(), low: min, high: max });
                }
                self.v09.party_creation_min = min;
                self.v09.party_creation_max = max;
                Ok(Some(None))
            }
            "set_price_rate_for_item" => {
                require_arity(op, 2)?;
                let item = self.read_val(locals, &op.args[0]);
                let pct = self.read_val(locals, &op.args[1]);
                self.v09.price_rate_items.insert(item, pct);
                Ok(Some(None))
            }
            "set_price_rate_for_item_type" => {
                require_arity(op, 2)?;
                let ty = self.read_val(locals, &op.args[0]);
                let pct = self.read_val(locals, &op.args[1]);
                self.v09.price_rate_types.insert(ty, pct);
                Ok(Some(None))
            }
            "store01_random_parties_in_range" => {
                require_arity(op, 2)?;
                let low = self.read_val(locals, &op.args[0]);
                let high = self.read_val(locals, &op.args[1]);
                if high <= low || high - low < 2 {
                    return Err(SimError::InvalidRange { op: name.to_owned(), low, high });
                }
                let span = (high - low) as u64;
                let first = low + (self.next_rand_u64() % span) as i64;
                let mut second = low + (self.next_rand_u64() % (span - 1)) as i64;
                if second >= first {
                    second += 1;
                }
                self.regs[0] = first;
                self.regs[1] = second;
                Ok(Some(None))
            }
            "store_attribute_level" => {
                require_arity(op, 3)?;
                let troop = self.read_val(locals, &op.args[1]);
                let attr = self.read_val(locals, &op.args[2]);
                let v = self.troop_state(troop).attributes.get(&attr).copied().unwrap_or(0);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_proficiency_level" => {
                require_arity(op, 3)?;
                let troop = self.read_val(locals, &op.args[1]);
                let prof = self.read_val(locals, &op.args[2]);
                let v = self.troop_state(troop).proficiencies.get(&prof).copied().unwrap_or(0);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_skill_level" => {
                require_arity_range(op, 2, 3)?;
                let skill = self.read_val(locals, &op.args[1]);
                let troop = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0);
                let v = self.troop_state(troop).skills.get(&skill).copied().unwrap_or(0);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_distance_to_party_from_party" => {
                require_arity(op, 3)?;
                let p1 = self.read_val(locals, &op.args[1]);
                let p2 = self.read_val(locals, &op.args[2]);
                let a = self.party_position(p1);
                let b = self.party_position(p2);
                // Parties are told apart in the units their records are placed in: Native
                // asks `lt, ":distance", 2` for "at the gate" (a whole number, cut off).
                let far = (pos_distance_um(&a, &b) / 1_000_000.0) as i64;
                self.write_val(locals, &op.args[0], far, name)?;
                Ok(Some(None))
            }
            "store_faction_of_party" => {
                require_arity(op, 2)?;
                let party = self.read_val(locals, &op.args[1]);
                let v = self.party_state(party).faction;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_free_inventory_capacity" => {
                require_arity_range(op, 1, 2)?;
                let troop = op.args.get(1).map(|a| self.read_val(locals, a)).unwrap_or(0);
                let st = self.troop_state(troop);
                let used = st.inventory.values().filter(|s| s.item >= 0).count() as i64;
                let v = st.inventory_capacity.saturating_sub(used).max(0);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_item_kind_count" => {
                require_arity_range(op, 2, 3)?;
                let item = self.read_val(locals, &op.args[1]);
                let troop = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0);
                let st = self.troop_state(troop);
                let total = st
                    .inventory
                    .values()
                    .filter(|s| s.item == item && s.item >= 0)
                    .map(|s| s.amount)
                    .fold(0i64, |a, b| a.wrapping_add(b));
                self.write_val(locals, &op.args[0], total, name)?;
                Ok(Some(None))
            }
            "store_item_value" => {
                require_arity(op, 2)?;
                let item = self.read_val(locals, &op.args[1]);
                let v = self.item_values.get(&item).copied().unwrap_or(0);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_num_free_stacks" | "store_num_free_prisoner_stacks" => {
                require_arity(op, 2)?;
                let party = self.read_val(locals, &op.args[1]);
                let (map, is_pri) = if name == "store_num_free_stacks" {
                    (&self.party_member_stacks, false)
                } else {
                    (&self.party_prisoner_stacks, true)
                };
                let _ = is_pri;
                let used = map.get(&party).map_or(0, |l| l.len() as i64);
                // No capacity constant is evidenced in the kit; fixed stack
                // ceiling of 64 (guess) backs the free-slot count.
                let v = (PARTY_STACK_LIMIT - used).max(0);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_num_parties_created" => {
                require_arity(op, 2)?;
                let template = self.read_val(locals, &op.args[1]);
                let v = self.v09.created_parties.get(&template).copied().unwrap_or(0);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_num_parties_destroyed" => {
                require_arity(op, 2)?;
                let template = self.read_val(locals, &op.args[1]);
                let v = self.v09.destroyed_parties.get(&template).copied().unwrap_or(0);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_num_parties_destroyed_by_player" => {
                require_arity(op, 2)?;
                let template = self.read_val(locals, &op.args[1]);
                let v = self.v09.destroyed_by_player_parties.get(&template).copied().unwrap_or(0);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_num_parties_of_template" => {
                require_arity(op, 2)?;
                let template = self.read_val(locals, &op.args[1]);
                let parties = self.parties.clone();
                let v = parties
                    .iter()
                    .filter(|&&p| self.party_state(p).template_id == template)
                    .count() as i64;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_num_regular_prisoners" => {
                require_arity(op, 2)?;
                let party = self.read_val(locals, &op.args[1]);
                let heroes = &self.hero_troops;
                let v = self
                    .party_prisoner_stacks
                    .get(&party)
                    .map_or(0, |l| {
                        l.iter().filter(|s| !heroes.contains(&s.troop)).map(|s| s.count).sum()
                    });
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_party_size" => {
                require_arity_range(op, 1, 2)?;
                let party = op.args.get(1).map(|a| self.read_val(locals, a)).unwrap_or(0);
                let v = self
                    .roster_total(false, party)
                    .wrapping_add(self.roster_total(true, party));
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_party_size_wo_prisoners" => {
                require_arity_range(op, 1, 2)?;
                let party = op.args.get(1).map(|a| self.read_val(locals, a)).unwrap_or(0);
                let v = self.roster_total(false, party);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_random_armor" | "store_random_equipment" | "store_random_horse" => {
                require_arity(op, 1)?;
                let mut pool: Vec<i64> = self
                    .item_types
                    .iter()
                    .filter(|(_, ty)| {
                        let ty = **ty;
                        match name {
                            "store_random_horse" => ty == crate::ITP_TYPE_HORSE,
                            "store_random_armor" => (12..=15).contains(&ty),
                            _ => !(ty == crate::ITP_TYPE_HORSE || (12..=15).contains(&ty)),
                        }
                    })
                    .map(|(&item, _)| item)
                    .collect();
                pool.sort_unstable();
                let v = if pool.is_empty() {
                    0
                } else {
                    let idx = (self.next_rand_u64() % pool.len() as u64) as usize;
                    pool[idx]
                };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_random_party_in_range" | "store_random_quest_in_range"
            | "store_random_troop_to_capture" | "store_random_troop_to_raise" => {
                require_arity(op, 3)?;
                let low = self.read_val(locals, &op.args[1]);
                let high = self.read_val(locals, &op.args[2]);
                if high <= low {
                    return Err(SimError::InvalidRange { op: name.to_owned(), low, high });
                }
                let span = (high as i128 - low as i128) as u64;
                let v = low.wrapping_add((self.next_rand_u64() % span) as i64);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_random_party_of_template" => {
                require_arity(op, 2)?;
                let template = self.read_val(locals, &op.args[1]);
                let parties: Vec<i64> = self
                    .parties
                    .iter()
                    .copied()
                    .filter(|&p| self.party_state(p).template_id == template)
                    .collect();
                if parties.is_empty() {
                    Ok(Some(Some(false)))
                } else {
                    let idx = (self.next_rand_u64() % parties.len() as u64) as usize;
                    let p = parties[idx];
                    self.write_val(locals, &op.args[0], p, name)?;
                    Ok(Some(Some(true)))
                }
            }
            "store_troop_count_companions" | "store_troop_count_prisoners" => {
                require_arity_range(op, 2, 3)?;
                let troop = self.read_val(locals, &op.args[1]);
                let party = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0);
                let prisoners = name == "store_troop_count_prisoners";
                let v = self.roster_count_of(prisoners, party, troop);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_troop_kind_count" => {
                // Deprecated header-only op; easy-kit params are
                // (destination, troop_id); counts main-party members (guess).
                require_arity(op, 2)?;
                let troop = self.read_val(locals, &op.args[1]);
                let v = self.roster_count_of(false, 0, troop);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "store_troop_value" => {
                require_arity(op, 2)?;
                let troop = self.read_val(locals, &op.args[1]);
                let v = self.v09.troop_values.get(&troop).copied().unwrap_or(0);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(Some(None))
            }
            "troops_can_join" | "troops_can_join_as_prisoner" => {
                require_arity(op, 1)?;
                let n = self.read_val(locals, &op.args[0]);
                let companions = name == "troops_can_join";
                Ok(Some(Some(self.party_free_capacity(0, companions) >= n)))
            }

            _ => Ok(None),
        }
    }

    /// Computes (current deform frame rounded to nearest, progress 0..=100)
    /// from the recorded `PropDeform` and the mission clock.
    fn prop_deform_state(&self, id: i64) -> (i64, i64) {
        let Some(d) = self.prop_instances.get(&id).and_then(|p| p.deform.as_ref()) else {
            return (0, 100);
        };
        if d.mode == "to_time" {
            return (d.value, 100);
        }
        if d.duration_ms <= 0 {
            return (d.end_frame, 100);
        }
        let elapsed = (self.mission_clock_ms - d.start_ms).max(0);
        let (num, den, frame) = if d.mode == "range" {
            if elapsed >= d.duration_ms {
                return (d.end_frame, 100);
            }
            (elapsed, d.duration_ms, interpolate_frame(d.start_frame, d.end_frame, elapsed, d.duration_ms))
        } else {
            let pos = elapsed % d.duration_ms;
            (pos, d.duration_ms, interpolate_frame(d.start_frame, d.end_frame, pos, d.duration_ms))
        };
        let progress = ((num as i128 * 100) / den as i128).clamp(0, 100) as i64;
        (frame, progress)
    }
}

/// Party member/prisoner stack ceiling backing `store_num_free_stacks`:
/// the kit documents no capacity constant (guess).
const PARTY_STACK_LIMIT: i64 = 64;

fn pos_distance_um(a: &Pos, b: &Pos) -> f64 {
    let dx = (a.x_um as i128 - b.x_um as i128) as f64;
    let dy = (a.y_um as i128 - b.y_um as i128) as f64;
    let dz = (a.z_um as i128 - b.z_um as i128) as f64;
    (dx * dx + dy * dy + dz * dz).sqrt()
}

fn interpolate_frame(start: i64, end: i64, elapsed: i64, duration: i64) -> i64 {
    let delta = end as i128 - start as i128;
    let num = delta * elapsed as i128;
    let den = duration as i128;
    let rounded = if num >= 0 { (num + den / 2) / den } else { -((-num + den / 2) / den) };
    start.saturating_add(rounded as i64)
}
