# uw_sim eksik işlem envanteri (V01)

> **Güncel durum (V10 sonrası, 2026-12-19):** V02–V10 bitti. `uw sim --list`: `supported_ops 1062`, `classified_ops 1061`, 35 sınıf; çağrılabilir kit eksiği **0** (yalnız `neg`/`this_or_next` önek bayrağı, çağrılınca `UnsupportedOp`). Aşağıdaki aile tabloları V01 anındaki envanterdir (tarihçe); hiçbir işlem oyunla kanıtlanmış değildir, `tahmin` etiketlileri CHECKUP ister.

> Durum: **envanter** (2026-12-19, V01). Kaynaklar: `kit-meta/easy/ops.json` (1.060 native), `crates/uw_sim/src/ops.rs` (`supported_ops`, `op_classes`, `sim_only_ops`), `kit-meta/anlam/islemler/ops-01.json`..`ops-06.json`, `kit-meta/aciklama/ops.json`, `docs/bilgi/UI_ENVANTER.md`, `docs/acikkaynakarastirma/ozet_motor_sim.md`. `Module_system 1.171/` ve `kit-meta/` yalnız okundu; davranış uydurulmadı.

## 1. Sayılar (komut çıktısından)

- **Kit toplamı:** 1.060 (`kit-meta/easy/ops.json` `ops` = 1.060, 1.060 tekil ad).
- **`supported_ops()`:** 327 ad = **323 kit native** + **3 makro takma adı** (`neq`, `lt`, `le`; kit doğalı değil, derleyici `neg|eq` / `neg|ge` / `neg|gt` üretir) + **1 yalnız-sim** (`str_store_result_string`; `sim_only_ops()`).
- **Desteklenmeyen eksik:** 737 (`1060 - 323`). Bu belge bu 737'nin tamamını ailelere böler.
- **Bağımsız Warband opcode yorumlayıcısı yoktur** (`ozet_motor_sim.md:18`): anlam kitten/anlam kaydından, motora bağlı davranış oyun deneyinden gelir.
- **Kaynak kapsaması (737 eksik):** anlam kaydı 737/737 (güven: yüksek 459, orta 266, düşük 12); `aciklama` 737/737 (yüksek 520, orta 183, düşük 34; bilinmeyen alanı dolu 1); `kosul=true` 112; anlam notu tahmin/addan çıkarım işaretli `~` 78; `UI_ENVANTER.md`'de geçen 12.

## 2. Aile özeti (tam bölme: toplam 1.060, eksik 737)

| Aile | Kapsam kuralı (kit native) | Toplam | Destekli | Eksik | V görevi |
|---|---|---:|---:|---:|---|
| V02 party_* | ad `party_*` | 93 | 34 | 59 | V02 |
| V03 troop_* | ad `troop_*` | 53 | 10 | 43 | V03 |
| V04 agent_*/mission_* | ad `agent_*` veya `mission_*` | 140 | 7 | 133 | V04 |
| V05 str_*/metin | ad `str_*` + önek dışı metin/mesaj/tutorial/talk_info (18 ad: `display_*_message`, `set_show_messages`, `dialog_box`, `question_box`, `tutorial_*`, `talk_info_*`, `set_tooltip_text`, `send_message_to_url`, `set_result_string`; bunların 3'ü destekli, 15'i eksik) | 47 | 19 | 28 | V05 |
| V06 item_*/inventory_* | ad `item_*` (`inventory_*` öneki kitte yok; envanter işlemleri `troop_*` altında V03'te) | 32 | 4 | 28 | V06 |
| V07 faction_*/quest_*/scene_* | ad `faction_*`, `quest_*` veya `scene_*` | 42 | 21 | 21 | V07 |
| V08 overlay_*/presentation_* | adı `overlay` içeren 45 + 4 sunum kontrolü (`start_presentation`, `start_background_presentation`, `presentation_set_duration`, `is_presentation_active`) | 49 | 47 | 2 | V08 |
| V09 map_* | ad `map_*` | 4 | 0 | 4 | V09 |
| V09 math/reg/çekirdek | aritmetik/denetim/koşul/çekirdek döngü/trigger + önek bayrakları (açık liste §12) | 62 | 51 | 11 | V09 |
| V09 diğer | yukarıdakilerin dışındaki her şey; §13'te 11 alt aileye bölünür | 538 | 130 | 408 | V09 |
| **Toplam** | | **1060** | **323** | **737** | |

V09 `diğer` 408 eksiğin alt aileleri (hepsi V09):

| V09 alt ailesi | Eksik |
|---|---:|
| ekran/UI-girdi (V08 adayı) | 63 |
| oyuncu/profil (player_*, profile_*, set_player_troop) | 37 |
| multiplayer/server/team | 83 |
| options/ayarlar/durum | 21 |
| konum/geometri/fizik/zaman | 21 |
| ses/müzik | 9 |
| grafik/ışık/shader/parçacık | 26 |
| sahne-prop deform/fizik (prop_instance_*) | 7 |
| spawn/savaş/sahne-konuk | 49 |
| görev/karşılaşma/not/başarım | 34 |
| parti/asker/ekonomi-stok yardımcıları (önek dışı) | 58 |
| **Toplam** | **408** |

**Öneri sırası:** V02 → V03 → V04 → V05 → V06 → V07 → V08 → V09 (önce `math/reg/çekirdek`, `map_*`, sonra §13 tablosundaki sıra: options/ayarlar → ses → grafik → konum/geometri → prop deform → görev/ekonomi yardımcıları → spawn/savaş → oyuncu/profil → ekran/UI → multiplayer/server/team).

## 3. Kaynak kodu nasıl okunur

Her işlem satırı `ad:A<n>-<g>[bayraklar]` biçimindedir; **ad kitten** (`kit-meta/easy/ops.json` native) doğrulanmıştır. `A<n>` davranış anlam kaydının dosyasıdır: `A1`=`kit-meta/anlam/islemler/ops-01.json` … `A6`=`ops-06.json` (her işlemde `kisa`, `params`, `kosul`, `baglam`, `kanit`, `not`). Zorunlu imza/satır ayrıca `kit-meta/easy/ops.json` (`line`, `doc`, `params`) ve `kit-meta/aciklama/ops.json` (`kisa`, `uzun`, `guven`, `kaynak`, `bilinmeyen`) içindedir.

- `y` yüksek, `o` orta, `d` düşük anlam güveni. **`d` = kaynak zayıf — tahmin/oyun deneyi gerekli.**
- `k` = anlam `kosul=true` (koşul/lhs işareti); `UI` = `docs/bilgi/UI_ENVANTER.md`'de adı geçer; `ac:d` = `aciklama` güveni düşük; `ac:?` = `aciklama.bilinmeyen` dolu; `~` = anlam notu davranışın addan/tahminden çıkarıldığını söylüyor (**oyun deneyi önerilir**).
- **Kaynak yok — tahmin/oyun deneyi gerekli** işaretleri: `d`, `ac:d`, `~`, `ac:?`. Bunların dışındakilerde de motor fiziği/çizimi/zamanı gerektiren davranış oyun deneyi olmadan kanıtlanmış sayılmaz.
- Zorluk/öncelik notları plan tahminidir; davranış iddiası değildir.

## 4. V02 — party_* (59 eksik / 93 toplam)

- **Kaynak:** `A*` + `kit-meta/aciklama/ops.json`; çoğu `party_*` kayıt/özellik işlemi. Desteklenen 34'ü kadro (roster) ve harita-AI'si; eksikler kampanya/bağlanma/savaş bağlantısı/şablon/slot/ek ikon.
- **Zorluk/öncelik:** Yüksek öncelik (V10 örnek modları partilerle döner). Slot, şablon, moral, isim/ikon, bayrak, kapasite ve sayaçlar kolay-orta (kayıt alanı + Seed); `party_attach_to_party`/`party_detach`/`party_collect_attachments_to_party`/`party_join*`/`party_get_cur_town`/`party_get_current_terrain`/`party_end_battle`/`party_leave_cur_battle`/`party_relocate_near_party` ve `party_*_dna` motor-hareket/savaş bağlantılı — kayıt + belirlenimci varsayılan, gerçek anlam oyun deneyiyle. `party_join`, `party_join_as_prisoner`, `party_set_extra_icon`, `party_can_join*`, `party_stack_get_troop_dna` anlam notu zayıf/tahmin.
- **Öneri:** Önce kayıt alanları (slot/template/morale/name/faction/flags/icon/note), sonra bağlantı/savaş alanları; zayıf notluları `tahmin` diye işaretle.

```text
party_add_particle_system:A4-y
party_add_template:A4-y
party_add_xp:A4-y
party_add_xp_to_stack:A3-o,~
party_attach_to_party:A3-o
party_can_join:A1-o,k,ac:d
party_can_join_as_prisoner:A1-o,k,ac:d
party_can_join_party:A1-y,k,ac:d
party_clear_particle_systems:A4-y
party_collect_attachments_to_party:A3-o
party_detach:A3-o,~
party_end_battle:A1-y
party_get_attached_party_with_rank:A4-y
party_get_attached_to:A4-y
party_get_battle_opponent:A4-y
party_get_cur_town:A3-o,~
party_get_current_terrain:A3-o
party_get_free_companions_capacity:A3-o
party_get_free_prisoners_capacity:A3-o
party_get_helpfulness:A3-o
party_get_icon:A4-y
party_get_ignore_with_player_party:A3-o
party_get_morale:A4-y
party_get_num_attached_parties:A4-y
party_get_skill_level:A4-y
party_get_template_id:A3-o
party_ignore_player:A3-y
party_is_active:A1-y,k
party_is_in_any_town:A1-y,k
party_is_in_town:A1-o,k
party_join:A3-d,~
party_join_as_prisoner:A3-d,~
party_leave_cur_battle:A3-o,~
party_prisoner_stack_get_troop_dna:A3-o,ac:d
party_quick_attach_to_current_battle:A3-y
party_relocate_near_party:A3-o
party_remove_members_wounded_first:A3-o,~
party_set_aggressiveness:A3-o,~
party_set_bandit_attraction:A3-y
party_set_banner_icon:A4-y
party_set_courage:A3-o,~
party_set_extra_icon:A4-d
party_set_extra_text:A3-o,~
party_set_faction:A3-o,~
party_set_flags:A3-y
party_set_helpfulness:A3-y
party_set_icon:A4-y
party_set_ignore_with_player_party:A3-o
party_set_marshall:A3-o
party_set_morale:A4-y
party_set_name:A3-o,~
party_set_next_battle_simulation_time:A3-y
party_set_note_available:A2-y
party_stack_get_troop_dna:A3-o,ac:d
party_template_get_slot:A2-y
party_template_set_slot:A2-y
party_template_slot_eq:A2-y,k
party_template_slot_ge:A2-y,k
party_upgrade_with_xp:A4-y
```

## 5. V03 — troop_* (43 eksik / 53 toplam)

- **Kaynak:** `A*` + `AC`; envanter işlemleri `troop_*` altında buradadır (ayrı `inventory_*` öneki kitte yok). 10 destekli (slot, isim, kahramanlık, fraksiyon, altın, `troop_add_item`); 43 eksik.
- **Zorluk/öncelik:** V06'dan önce gerekli (eşya envanteri askerde tutulur). Envanter yuvaları/modifikatörleri/ekip/sıralama/otomatik-ekip/guarantee bayrakları veri modeliyle kolay-orta; yükseltme (`troop_get_upgrade_troop`), XP/beceri/yetkinlik/nitelik (`troop_raise_*`, `troop_add_proficiency_points`), `troop_set_health/age`, `troop_loot_troop`, `troop_join*` kuralları kitten sabit/kanıt ister. `troop_set_face_keys`/`troop_set_face_key_from_current_profile` yüz kodlarına bağlı (V08/oyuncu ile ortak).
- **Öneri:** Envanter yuva modelini ve `troop_add_items`/`remove_items`/`clear_inventory`/`sort_inventory`/`ensure_inventory_space`'i önce yap; yükseltme ve yetenek formüllerini `kit-meta/anlam` + Native kullanımı yoksa `oyun deneyi` işaretle.

```text
troop_add_items:A3-o,~
troop_add_merchandise:A3-o,~
troop_add_merchandise_with_faction:A3-y
troop_add_proficiency_points:A3-o,~
troop_clear_inventory:A3-o,~
troop_ensure_inventory_space:A3-o,~
troop_equip_items:A3-y
troop_get_class:A3-o
troop_get_inventory_capacity:A3-o
troop_get_inventory_slot:A3-o
troop_get_inventory_slot_modifier:A3-o
troop_get_type:A3-o
troop_get_upgrade_troop:A3-y
troop_get_xp:A3-o
troop_has_item_equipped:A1-y,k
troop_inventory_slot_get_item_amount:A3-o
troop_inventory_slot_get_item_max_amount:A3-o
troop_inventory_slot_set_item_amount:A3-o,~
troop_is_guarantee_horse:A1-y,k
troop_is_guarantee_ranged:A1-y,k
troop_is_mounted:A1-y,k
troop_is_wounded:A3-y,k
troop_join:A3-o,~
troop_join_as_prisoner:A3-o,~
troop_loot_troop:A3-o
troop_raise_attribute:A3-o,~
troop_raise_proficiency:A3-o,~
troop_raise_proficiency_linear:A3-y
troop_raise_skill:A3-o,~
troop_remove_item:A3-o,~
troop_remove_items:A3-o
troop_set_age:A3-y
troop_set_auto_equip:A3-o
troop_set_class:A3-o,~
troop_set_face_key_from_current_profile:A3-o,~
troop_set_face_keys:A6-y
troop_set_health:A3-o
troop_set_inventory_slot:A3-o,~
troop_set_inventory_slot_modifier:A3-o,~
troop_set_note_available:A2-y
troop_set_plural_name:A3-o,~
troop_set_type:A3-o
troop_sort_inventory:A3-o,~
```

## 6. V04 — agent_* ve mission_* (133 eksik / 140 toplam)

- **Kaynak:** `A*` + `AC`; 117 `agent_*` işleminden yalnız 5'i (konum + slot) destekli, 112 eksik; 23 `mission_*` işleminden 2'si destekli, 21 eksik. Toplam 133 eksik.
- **Zorluk/öncelik:** En büyük ve en zor aile; yüksek öncelik. Ajan gövde/savaş/AI durumu (can, zırh, silah, animasyon, hedef, takım, ilişki, scripted mod, at/binek, düşürme) motor-savaş sahipli; `mission_*` kamera, süre hızı, talk/duel, override eşya, gömme zorluğu. Sim için öneri: `Agent` kaydı + Seed ile alan okuma/yazma, savaş sonucu ve hasar için belirlenimci kural yoksa **kayıt/dispatch + varsayılan**; gerçek balistik/AI kararı oyun deneyi. `agent_ai_get_behavior_target` gibi bazıları adından çıkarılmış (`~`), `agent_deliver_damage_to_agent*`, `agent_set_animation*`, `mission_cam_*` görsel/fizik.
- **Öneri:** Önce sorgu/özellik (`agent_get_*`, `agent_is_*`, slot zaten var), sonra ayar (`agent_set_*`), sonra aksiyon (`agent_equip_item`, `agent_set_attached_scene_prop*`, `agent_start_running_away`, `agent_play_sound`); `mission_*` ayrı alt bölüm olarak kamera/talk/override.

```text
agent_add_offer_with_timeout:A4-y
agent_add_relation_with_agent:A4-y
agent_ai_get_behavior_target:A5-o,k,~
agent_ai_get_cached_enemy:A6-y
agent_ai_get_look_target:A5-o,k,~
agent_ai_get_move_target:A5-o,k,~
agent_ai_get_num_cached_enemies:A6-y
agent_ai_set_aggressiveness:A4-y
agent_ai_set_always_attack_in_melee:A4-y
agent_ai_set_can_crouch:A5-y
agent_ai_set_interact_with_player:A5-y
agent_check_offer_from_agent:A4-y,k
agent_clear_relations_with_agents:A4-o
agent_clear_scripted_mode:A4-o
agent_deliver_damage_to_agent:A4-y
agent_deliver_damage_to_agent_advanced:A4-y
agent_equip_item:A4-y
agent_fade_out:A4-o
agent_force_rethink:A4-o
agent_get_accuracy_modifier:A5-y,k
agent_get_action_dir:A4-y
agent_get_ammo:A4-y
agent_get_ammo_for_slot:A4-y
agent_get_animation:A4-y
agent_get_attached_scene_prop:A4-o
agent_get_attack_action:A4-y
agent_get_bone_position:A5-y
agent_get_class:A4-o,ac:d
agent_get_combat_state:A4-o
agent_get_crouch_mode:A5-y,k
agent_get_damage_modifier:A5-y,k
agent_get_defend_action:A4-y
agent_get_division:A4-o
agent_get_entry_no:A4-o,ac:d
agent_get_group:A4-o
agent_get_horse:A4-o
agent_get_item_cur_ammo:A5-o,k
agent_get_item_id:A4-o
agent_get_item_slot:A4-y
agent_get_kill_count:A4-y
agent_get_look_position:A4-o
agent_get_number_of_enemies_following:A4-o
agent_get_party_id:A4-o
agent_get_player_id:A4-o
agent_get_reload_speed_modifier:A5-y,k
agent_get_rider:A4-o
agent_get_scripted_destination:A4-o
agent_get_simple_behavior:A4-y
agent_get_speed:A4-o
agent_get_speed_modifier:A5-y,k
agent_get_team:A4-y
agent_get_time_elapsed_since_removed:A4-d
agent_get_troop_id:A4-o
agent_get_use_speed_modifier:A5-y,k
agent_get_wielded_item:A4-y
agent_has_item_equipped:A4-y,k
agent_is_active:A4-y,k
agent_is_alarmed:A4-y,k
agent_is_alive:A4-y,k
agent_is_ally:A4-y,k
agent_is_defender:A4-y,k
agent_is_human:A4-y,k
agent_is_in_line_of_sight:A4-y,k
agent_is_in_parried_animation:A4-y,k
agent_is_in_special_mode:A4-o,k,ac:d
agent_is_non_player:A4-y,k
agent_is_routed:A4-o,k,ac:d
agent_is_wounded:A4-y,k
agent_play_sound:A4-o
agent_refill_ammo:A4-o
agent_refill_wielded_shield_hit_points:A4-o
agent_set_accuracy_modifier:A5-y
agent_set_ammo:A4-y
agent_set_animation:A4-y
agent_set_animation_progress:A4-y
agent_set_attached_scene_prop:A4-o
agent_set_attached_scene_prop_x:A4-o
agent_set_attached_scene_prop_y:A4-o,ac:d
agent_set_attached_scene_prop_z:A4-o
agent_set_attack_action:A4-y
agent_set_crouch_mode:A5-y
agent_set_damage_modifier:A5-y
agent_set_defend_action:A4-y
agent_set_division:A4-o
agent_set_group:A4-o
agent_set_hit_points:A4-y
agent_set_horse_speed_factor:A4-y
agent_set_invulnerable_shield:A4-o
agent_set_is_alarmed:A4-y
agent_set_kick_allowed:A4-y
agent_set_look_target_agent:A4-o
agent_set_look_target_position:A4-o
agent_set_max_hit_points:A5-y,~
agent_set_no_death_knock_down_only:A4-y
agent_set_no_dynamics:A4-y
agent_set_position:A4-o
agent_set_ranged_damage_modifier:A5-y
agent_set_reload_speed_modifier:A5-y
agent_set_scripted_destination:A4-y
agent_set_scripted_destination_no_attack:A4-y
agent_set_speed_limit:A4-y
agent_set_speed_modifier:A5-y
agent_set_stand_animation:A4-o
agent_set_team:A4-y
agent_set_use_speed_modifier:A5-y
agent_set_visibility:A5-o
agent_set_walk_forward_animation:A4-o
agent_set_wielded_item:A4-o
agent_start_running_away:A4-y
agent_stop_running_away:A4-o
agent_stop_sound:A4-o
agent_unequip_item:A4-y
mission_cam_animate_to_aperture:A5-y
mission_cam_animate_to_position_and_aperture:A5-y
mission_cam_animate_to_screen_color:A5-y
mission_cam_clear_target_agent:A5-y
mission_cam_get_aperture:A5-y,k
mission_cam_get_position:A5-y
mission_cam_set_animation:A5-o,~
mission_cam_set_aperture:A5-o
mission_cam_set_position:A5-y
mission_cam_set_screen_color:A5-y
mission_cam_set_target_agent:A5-y
mission_disable_talk:A5-y
mission_enable_talk:A5-y
mission_get_time_speed:A5-y,k
mission_set_duel_mode:A5-y
mission_set_time_speed:A5-y
mission_time_speed_move_to_value:A5-y
mission_tpl_are_all_agents_spawned:A5-y,k
mission_tpl_entry_add_override_item:A5-y
mission_tpl_entry_clear_override_items:A5-y
mission_tpl_entry_set_override_flags:A5-y
```

## 7. V05 — str_* ve metin (28 eksik / 47 toplam)

- **Kaynak:** `A*` + `AC`; `str_*` 29 toplamdan 16 destekli (ad/link biçimleri, string kayıt), 13 eksik; önek dışı 18 metin/mesaj/tutorial/talk_info işleminden 3'ü destekli (`display_message`, `display_log_message`, `set_result_string`), 15'i eksik. Toplam 28 eksik.
- **Zorluk/öncelik:** Orta öncelik, kolay-orta. Metin tamponu, link biçimi, tarih, URL kodlaması, yüz kodu metni ve ekran kutusu/tutorial/talk_info durumu çoğunlukla kayıt; `str_encode_url` düşük güven (`d`: yerinde mi yeni register'a mı belirsiz → oyun deneyi), `str_store_date` tarih biçimi, `dialog_box`/`question_box`/`tutorial_*` gerçek arayüz davranışı, `send_message_to_url` dış çağrı (sim'de kayıt/no-op).
- **Öneri:** `str_store_*` ailesini (isim/link/date/facekeys/username/welcome) ve mesaj/tutorial kaydını birlikte yap; `str_encode_url` ve tarih biçimini tahmin işaretle.

```text
dialog_box:A3-o,~
display_debug_message:A3-y
question_box:A3-o
send_message_to_url:A1-y
set_show_messages:A3-y
set_tooltip_text:A3-o
str_encode_url:A6-d,~
str_store_date:A6-y
str_store_faction_name_link:A6-y
str_store_info_page_name_link:A6-y
str_store_party_name_link:A6-y
str_store_player_face_keys:A6-y
str_store_player_username:A6-y
str_store_quest_name_link:A6-y
str_store_server_name:A6-o
str_store_server_password:A6-o
str_store_troop_face_keys:A6-y
str_store_troop_name_link:A6-y
str_store_welcome_message:A6-o
talk_info_set_line:A5-y
talk_info_set_relation_bar:A5-y
talk_info_show:A5-o
tutorial_box:A3-o
tutorial_message:A3-o
tutorial_message_set_background:A3-y
tutorial_message_set_center_justify:A3-y
tutorial_message_set_position:A3-y
tutorial_message_set_size:A3-y
```

## 8. V06 — item_* ve inventory_* (28 eksik / 32 toplam)

- **Kaynak:** `A*` + `AC` + `kit-meta/easy/constants.json` (eşya türü/bayrak/yetkinlik sabitleri); `inventory_*` öneki kitte yok (envanter `troop_*` V03'te). 32 `item_*` işleminden 4 slot işlemi destekli, 28 eksik.
- **Zorluk/öncelik:** Yüksek öncelik (tüccarlık amiral gemisi), kolay-orta. Eşya özellik okuyucuları (`item_get_*`), `item_has_capability`/`item_has_property`/`item_has_faction`/`item_has_modifier` kayıt alanı + sabit maskeleri; `item_get_swing_damage`/`thrust_damage`/`*_damage_type`/`horse_charge_damage`/`food_quality`/`abundance` için formül/constant kanıtı kit/anlamda sınırlıysa oyun deneyi; `item_get_type`, ağırlık, değer, zırh, hız, mermi, kalkan yüksekliği veri alanı.
- **Öneri:** Önce doğrudan kayıt alanları (tür, değer, ağırlık, zırh, hasar, hız, menzil, mermi), sonra capability/property/faction/modifier; hasar formülleri belirsizse `tahmin` etiketle.

```text
item_get_abundance:A6-y
item_get_accuracy:A6-y
item_get_body_armor:A6-y
item_get_difficulty:A6-y
item_get_food_quality:A6-y
item_get_head_armor:A6-y
item_get_hit_points:A6-y
item_get_horse_charge_damage:A6-y
item_get_horse_maneuver:A6-y
item_get_horse_scale:A6-y
item_get_horse_speed:A6-y
item_get_leg_armor:A6-y
item_get_max_ammo:A6-y
item_get_missile_speed:A6-y
item_get_shield_height:A6-y
item_get_speed_rating:A6-y
item_get_swing_damage:A6-y
item_get_swing_damage_type:A6-y
item_get_thrust_damage:A6-y
item_get_thrust_damage_type:A6-y
item_get_type:A3-y
item_get_value:A6-y
item_get_weapon_length:A6-y
item_get_weight:A6-y
item_has_capability:A6-y,k
item_has_faction:A6-y,k
item_has_modifier:A6-y,k
item_has_property:A6-y,k
```

## 9. V07 — faction_*, quest_*, scene_* (21 eksik / 42 toplam)

- **Kaynak:** `A*` + `AC` + slot şemaları (`kit-meta/anlam/slotlar/` varsa; kit sabitleri). 42 toplamdan 21 destekli, 21 eksik: faction 4, quest 5, scene 12.
- **Zorluk/öncelik:** Orta öncelik, kolay-orta. Faction renk/ad/not; quest slot/not (`quest_get_slot` vb. mevcut 6 uzay slot modeline eklenir); scene: slotlar, izinli binek, gün saati, `scene_item_*`/`scene_spawned_item_*` örnek sayımı ve `replace_scene_items_with_scene_props` eşya yerleşimi kayıt; `scene_prop_enable_after_time` zamanlayıcı, `scene_prop_has_agent_on_it` ajan konumu ister, `scene_spawned_item_get_*` sahne örnek durumu. `map_free` gibi zayıf notlu olanlar V09 `map_*` alt ailesinde.
- **Öneri:** Slot/not/renk ve sahne eşya sayımı önce; `scene_prop_enable_after_time` için görev zamanı, `scene_prop_has_agent_on_it` için ajan konum kaydı.

```text
faction_get_color:A3-o
faction_set_color:A3-o,~
faction_set_name:A3-o,~
faction_set_note_available:A2-y
quest_get_slot:A2-y
quest_set_note_available:A2-y
quest_set_slot:A2-y
quest_slot_eq:A2-y,k
quest_slot_ge:A2-y,k
scene_allows_mounted_units:A4-y,k
scene_item_get_instance:A4-y,k
scene_item_get_num_instances:A4-o
scene_prop_enable_after_time:A4-d
scene_prop_get_slot:A2-y
scene_prop_has_agent_on_it:A4-y,k,ac:d
scene_prop_set_slot:A2-y
scene_prop_slot_eq:A2-y,k
scene_prop_slot_ge:A2-y,k
scene_set_day_time:A3-y
scene_spawned_item_get_instance:A4-o
scene_spawned_item_get_num_instances:A4-o
```

## 10. V08 — overlay_* ve presentation_* (2 eksik / 49 toplam)

- **Kaynak:** `docs/bilgi/UI_ENVANTER.md` (52 sunum/overlay işlemi + 5 tetik + kanıt haritası), `A*` + `AC`. `overlay` içeren 45 işlemin tamamı destekli; 4 sunum kontrolünden 2'si destekli (`start_presentation`, `presentation_set_duration`), 2'si eksik.
- **Zorluk/öncelik:** Kolay. `is_presentation_active` bir sunumun etkin olup olmadığını sorgular; `start_background_presentation` yalnız menüde arka plan sunumu başlatır (UI_ENVANTER'de geçer). Ekran/sunum durum kaydına `active_presentations` + sunum kimliği eklemek yeterli; gerçek çizim/zamanlama oyun deneyi.
- **Öneri (ekran durumu modeli):** V08 kapsamına **§13.1 `ekran/UI-girdi (V08 adayı)` 63 eksiği** de katılmalı: `change_screen_*` (16), `face_keys_*` (16), `tutorial_*` (6), `talk_info_*` (3), `dialog_box`/`question_box`, `show_*_details`, `close_item_details`, `set_tooltip_text`, `display_debug_message`, `set_show_messages`, `disable_menu_option`, `context_menu_add_item`, `close_order_menu`, `set_passage_menu`, `store_repeat_object`, `conversation_screen_is_active`, `set_conversation_speaker_*`, `store_conversation_*`, `is_zoom_disabled`, `set_zoom_amount`, `store_zoom_amount`, `position_get_screen_projection`, `key_*`/`game_key_*`/`mouse_*`, `omit_key_once`, `clear_omitted_keys`, `cur_item_*`, `set_background_mesh`, `set_current_color`, `send_message_to_url`.

```text
is_presentation_active:A2-o,k,UI
start_background_presentation:A2-y,UI
```

## 11. V09 — map_* (4 eksik / 4 toplam)

- **Kaynak:** `A*` + `AC`; 4 işlem de eksik. `map_free` koşulu (harita boşta mı; `AC` düşük güven + `map_free` Native'de yalnız trigger'da) ve üç `map_get_*_position_around_position` (kara/su/rastgele konum).
- **Zorluk/öncelik:** Orta; V09'un erken adımı. `map_get_*` harita/arazi verisi (Seed harita/konum) ister; rastgele olan tohumlu RNG kullanmalı; `map_free` durumu kayıt + zayıf kaynak (`ac:d`, oyun deneyi). Konum üretiminin daire/üçgen dağılımı ve su/arazi kuralı kit/anlamda yoksa oyun deneyi/tahmin.

```text
map_free:A1-o,k,ac:d
map_get_land_position_around_position:A3-o
map_get_random_position_around_position:A3-o
map_get_water_position_around_position:A3-o
```

## 12. V09 — math/reg/çekirdek (11 eksik / 62 toplam)

- **Kaynak:** `A*` + `AC` + `kit-meta/easy/ops.json` kod değerleri. Tam liste: destekli 51 (aritmetik 33, denetim/çekirdek döngü/trigger 14, koşul 4: `eq`, `gt`, `ge`, `is_between`; takma adlar `neq`/`lt`/`le` kit doğalı değil) + eksik 11.
- **Özel not (kanıt):** `else_try_begin` / `end_try` kullanımdan kalkmış eş adlardır (kolay kod 5 / 3, `else_try` / `try_end` ile aynı; `A1-y`). `neg` ve `this_or_next` **çağrılabilir işlem değil, önek bayrağıdır** (sırasıyla 0x80000000 / 0x40000000; `doc` `(neg|<operation>)` / `(this_or_next|<operation>)`; `A2-y`): derleyici bunları `neq/lt/le` gibi makrolara indirir; VM'de ayrı işlem gibi çalıştırılırsa yanlış olur. Kalanlar: `store_pow` (not: yorumdaki "karekök" yanlış, kuvvet; `A5-y`), `store_sqrt`, `store_trigger_param_2/3`, `shuffle_range` (yorum yok/tahmin `~`), `try_for_players` (oyuncu listesi; tek oyuncu bağlamı), `try_for_prop_instances` (sahne prop örnekleri döngüsü).
- **Zorluk/öncelik:** Kolay, V09'un ilk adımı. `store_pow`/`store_sqrt` sabit noktalı; `try_for_prop_instances` `try_for_agents`/`try_for_parties` desenine eklenir; `try_for_players` oyuncu kaydı gerektirir; `shuffle_range` kayıt aralığı karıştırır (tanım zayıf, oyun deneyi). `neg`/`this_or_next` için desteklenen listeye standart işlem olarak eklenmemeli; sınıflandırma testinde önek bayrağı olarak ele alınmalı.

```text
else_try_begin:A1-y
end_try:A1-y
neg:A2-y
shuffle_range:A5-o,~
store_pow:A5-y,k
store_sqrt:A5-y,k
store_trigger_param_2:A5-y,k
store_trigger_param_3:A5-y,k
this_or_next:A2-y
try_for_players:A1-y
try_for_prop_instances:A1-y
```

## 13. V09 — diğer (408 eksik, 11 alt aile)

Aşağıdaki alt aileler V09'un kapsam bölümüdür (öneri sırası §2'de); her satır `ad:A<n>-<g>[bayraklar]` (§3).

### 13.1 ekran/UI-girdi (V08 adayı) (63 eksik)

- **Kaynak/kapsam:** §10'daki ekran durumu modeli önerisi; `UI_ENVANTER.md` bu adların 12'sine değer (`key_*`/`game_key_*`/`mouse_*`/`show_item_details*`/`close_item_details`/`position_get_screen_projection` vb.). Ekran geçişleri (`change_screen_*` 16), yüz kodları (`face_keys_*` 16), tutorial/talk_info, dialog/question kutuları, giriş tuşları, yakınlaştırma, konuşmacı, `cur_item_*`, `store_repeat_object`, `send_message_to_url`.
- **Zorluk/öncelik:** Kolay-orta; V08'e devredilebilir veya V09'un ekran adımı. Durum kaydı (aktif ekran, yüz kodu alanları, tuş/fare basımı, kutu metinleri) çoğu; gerçek menü geçişi/çizim ve `send_message_to_url` dış çağrısı oyun deneyi. `face_keys_get/set_*` yüz kodunun bit düzeni kit/anlamda doğrulanmalı; `change_screen_*` kayıt + hedef ekran parametresi.

```text
change_screen_buy_mercenaries:A5-y
change_screen_controls:A5-y
change_screen_equip_other:A5-y
change_screen_exchange_members:A5-y
change_screen_exchange_with_party:A5-y
change_screen_give_members:A5-y
change_screen_loot:A5-y
change_screen_map:A5-o,~
change_screen_map_conversation:A5-y
change_screen_notes:A5-y
change_screen_options:A5-y
change_screen_quit:A5-y,ac:d
change_screen_trade:A5-y
change_screen_trade_prisoners:A5-y
change_screen_training:A5-y
change_screen_view_character:A5-y
clear_omitted_keys:A1-y
close_item_details:A2-y,UI
close_order_menu:A4-o
context_menu_add_item:A2-o
conversation_screen_is_active:A1-y,k
cur_item_add_mesh:A5-y
cur_item_set_material:A5-y
disable_menu_option:A5-o,ac:d,~
face_keys_get_age:A6-y
face_keys_get_beard:A6-y
face_keys_get_face_texture:A6-y
face_keys_get_hair:A6-y
face_keys_get_hair_color:A6-y
face_keys_get_hair_texture:A6-y
face_keys_get_morph_key:A6-y
face_keys_get_skin_color:A6-y
face_keys_set_age:A6-y
face_keys_set_beard:A6-y
face_keys_set_face_texture:A6-y
face_keys_set_hair:A6-y
face_keys_set_hair_color:A6-y
face_keys_set_hair_texture:A6-y
face_keys_set_morph_key:A6-y
face_keys_set_skin_color:A6-y
game_key_clicked:A1-y,k,UI
game_key_get_mapped_key_name:A1-y
game_key_is_down:A1-o,k,UI
is_zoom_disabled:A6-o,k
key_clicked:A1-y,k,UI
key_is_down:A1-y,k,UI
mouse_get_position:A1-y,UI
mouse_get_world_projection:A2-o,UI
omit_key_once:A1-y
position_get_screen_projection:A2-o,UI
set_background_mesh:A5-o,~
set_conversation_speaker_agent:A6-y
set_conversation_speaker_troop:A6-y
set_current_color:A5-y
set_passage_menu:A3-d,~
set_zoom_amount:A6-o
show_item_details:A2-y,UI
show_item_details_with_modifier:A2-y,UI
show_troop_details:A6-o,~
store_conversation_agent:A6-y
store_conversation_troop:A6-y
store_repeat_object:A1-y
store_zoom_amount:A6-o
```

### 13.2 oyuncu/profil (player_*, profile_*, set_player_troop) (37 eksik)

- **Kaynak/kapsam:** `player_*` 34 + `profile_*` 2 + `set_player_troop`. Çok oyunculu alanları (`player_get_slot`/`set_slot`/`slot_eq`/`slot_ge`, takım, admin, mute, ping, unique_id, skor, ölüm/kill) ile tek oyunculu alanları (ajan_id, troop_id, item_id, banner_id, face_keys, `player_has_item`, `player_add_spawn_item`, spawn item, kontrol) karışık.
- **Zorluk/öncelik:** Orta; kolay kayıt alanları + çok oyunculu kısımlar varsayılan/0. `player_get_slot` vb. için oyuncu slot uzayı eklenir; `player_set_face_keys`/`player_get_banner_id` yüz/banner biçimi (V08 ile ortak); `player_get_value_of_original_items` ve `player_item_slot_is_picked_up` zayıf/oyun deneyi.

```text
player_add_spawn_item:A1-y
player_control_agent:A1-y
player_get_agent_id:A1-y
player_get_banner_id:A1-y
player_get_death_count:A1-y
player_get_gender:A1-o
player_get_is_muted:A1-y
player_get_item_id:A1-y
player_get_kill_count:A1-y
player_get_ping:A1-o,~
player_get_score:A1-y
player_get_slot:A2-y
player_get_team_no:A1-y
player_get_troop_id:A1-y
player_get_unique_id:A1-y
player_get_value_of_original_items:A1-y
player_has_item:A1-y,k
player_is_active:A1-y,k
player_is_admin:A1-y,k
player_is_busy_with_menus:A1-y,k
player_item_slot_is_picked_up:A1-y,k
player_save_picked_up_items_for_next_spawn:A1-y
player_set_death_count:A1-y
player_set_face_keys:A6-y
player_set_is_admin:A1-y
player_set_is_muted:A1-y
player_set_kill_count:A1-y
player_set_score:A1-y
player_set_slot:A2-y
player_set_team_no:A1-o,ac:d
player_set_troop_id:A1-o,ac:d
player_slot_eq:A2-y,k
player_slot_ge:A2-y,k
player_spawn_new_agent:A1-y
profile_get_banner_id:A1-y
profile_set_banner_id:A1-y
set_player_troop:A1-y
```

### 13.3 multiplayer/server/team (83 eksik)

- **Kaynak/kapsam:** `multiplayer_*` 22, `server_*` 26, `team_*` 25 + ban/kick/saved ban/select_enemy/takım sayıları (10) = 83. Tamamı motorun çok oyunculu sunucu/istemci sahipliğinde; tek oyunculu simde karşılığı yok.
- **Zorluk/öncelik:** Uygulaması kolay (kayıt/ayar/varsayılan: `server_get_*` 0/1, `server_set_*` sakla, `multiplayer_send_*` no-op/kayıt, `team_get/set_slot`), **davranış doğrulaması oyun deneyi** (`coverage_classes.rs` STOP notu: `[DENEY]`). V09'un son adımı; V10'da çökmeden geçmek için varsayılan/kayıt yeter, gerçek ağ protokolü taklit edilmez.

```text
ban_player:A1-y
ban_player_using_saved_ban_info:A1-o,ac:d
get_max_players:A1-y
kick_player:A1-y
multiplayer_clear_scene:A1-o
multiplayer_find_spawn_point:A1-o
multiplayer_get_my_gold:A1-y
multiplayer_get_my_player:A1-y
multiplayer_get_my_team:A1-y
multiplayer_get_my_troop:A1-y
multiplayer_is_dedicated_server:A1-y,k
multiplayer_is_server:A1-y,k
multiplayer_make_everyone_enemy:A1-o
multiplayer_send_2_int_to_player:A1-y
multiplayer_send_2_int_to_server:A1-y
multiplayer_send_3_int_to_player:A1-y
multiplayer_send_3_int_to_server:A1-y
multiplayer_send_4_int_to_player:A1-y
multiplayer_send_4_int_to_server:A1-y
multiplayer_send_int_to_player:A1-y
multiplayer_send_int_to_server:A1-y
multiplayer_send_message_to_player:A1-y
multiplayer_send_message_to_server:A1-o
multiplayer_send_string_to_player:A1-y
multiplayer_send_string_to_server:A1-y
multiplayer_set_my_troop:A1-o,ac:d
num_active_teams_le:A2-y,k
save_ban_info_of_player:A1-y
select_enemy:A3-o
server_add_message_to_log:A1-y
server_get_add_to_game_servers_list:A1-o
server_get_anti_cheat:A2-o
server_get_changing_game_type_allowed:A1-y
server_get_combat_speed:A1-y
server_get_control_block_dir:A1-o
server_get_friendly_fire:A1-y
server_get_friendly_fire_damage_friend_ratio:A1-o
server_get_friendly_fire_damage_self_ratio:A1-o
server_get_ghost_mode:A1-o
server_get_max_num_players:A1-y
server_get_melee_friendly_fire:A1-y
server_get_renaming_server_allowed:A1-y
server_set_add_to_game_servers_list:A1-o
server_set_anti_cheat:A2-y
server_set_combat_speed:A1-y
server_set_control_block_dir:A1-y
server_set_friendly_fire:A1-y
server_set_friendly_fire_damage_friend_ratio:A1-y
server_set_friendly_fire_damage_self_ratio:A1-y
server_set_ghost_mode:A1-o
server_set_max_num_players:A1-y
server_set_melee_friendly_fire:A1-y
server_set_name:A1-y
server_set_password:A1-y
server_set_welcome_message:A1-y
store_normalized_team_count:A6-y
store_remaining_team_no:A6-o
team_get_bot_death_count:A1-y
team_get_bot_kill_count:A1-y
team_get_faction:A1-y
team_get_gap_distance:A4-o
team_get_hold_fire_order:A4-o
team_get_kill_count:A1-y
team_get_leader:A4-o
team_get_movement_order:A4-o
team_get_order_position:A4-o
team_get_riding_order:A4-o
team_get_score:A1-y
team_get_slot:A2-o
team_get_weapon_usage_order:A4-o
team_give_order:A4-o
team_set_bot_death_count:A1-o,ac:d
team_set_bot_kill_count:A1-o,ac:d
team_set_faction:A1-y
team_set_leader:A4-o
team_set_order_listener:A4-y
team_set_order_position:A4-o
team_set_relation:A4-y
team_set_score:A1-y
team_set_slot:A2-o
team_slot_eq:A2-o,k
team_slot_ge:A2-o,k
teams_are_enemies:A4-y,k
```

### 13.4 options/ayarlar/durum (21 eksik)

- **Kaynak/kapsam:** `options_get_*`/`options_set_*` 12 (battle_size, campaign_ai, combat_ai, combat_speed, damage_to_friends/player) + zorluk/campaign_ai/trial/edit_mode/meta/ironman/auto_save/overtime (9).
- **Zorluk/öncelik:** Kolay; `options_set_*` değeri `options_get_*` okur (varsayılanlar için kit/Native ayar dosyası veya oyun deneyi; varsayılan değer uydurulmamalı, belgede `tahmin` işaretle). `game_get_reduce_campaign_ai`, `get_average_game_difficulty` Seed/ayar; `is_edit_mode_enabled`, `in_meta_mission`, `is_trial_version` durum bayrağı (varsayılan 0); `auto_set_meta_mission_at_end_commited` anlam güveni düşük (`d`) — oyun deneyi.

```text
allow_ironman:A2-y
auto_save:A2-o
auto_set_meta_mission_at_end_commited:A3-d,ac:d,~
game_get_reduce_campaign_ai:A1-y
game_in_multiplayer_mode:A1-y,k
get_average_game_difficulty:A2-y
in_meta_mission:A1-y,k
is_edit_mode_enabled:A1-y,k
is_trial_version:A1-y,k
options_get_battle_size:A1-y
options_get_campaign_ai:A1-y
options_get_combat_ai:A1-y
options_get_combat_speed:A1-y
options_get_damage_to_friends:A1-y
options_get_damage_to_player:A1-y
options_set_battle_size:A1-y
options_set_campaign_ai:A1-y
options_set_combat_ai:A1-y
options_set_combat_speed:A1-y
options_set_damage_to_friends:A1-y
options_set_damage_to_player:A1-y
```

### 13.5 konum/geometri/fizik/zaman (21 eksik)

- **Kaynak/kapsam:** `position_*` ekleri (yere/araziye uzaklık, görüş hattı, arkada mı, zemine oturtma), açı/mesafe/kare-mesafe metrikleri, `get_scene_boundaries`, `cast_ray`, `set_position_delta`, `set_physics_delta_time` (varsayılan 0.025 sn), `get_trigger_object_position`, `store_current_scene`, `is_currently_night`, `rest_for_hours(_interactive)`, `get_operation_set_version`, `get_level_boundary`.
- **Zorluk/öncelik:** Orta; saf matematik olanlar (`get_angle_between_positions`, kare mesafe, metre) kolay; arazi/zemin/görüş hattı `position_get_distance_to_terrain`/`ground_level`/`has_line_of_sight`/`set_z_to_ground_level`/`cast_ray`/`get_scene_boundaries` arazi+mesh verisi ister, kanıt yoksa oyun deneyi. `get_operation_set_version` sürüm değeri yorumda yok; `rest_for_hours` oyun saati ilerletir (kayıt). `set_physics_delta_time` yalnız ayar.

```text
cast_ray:A5-y,k
get_angle_between_positions:A2-y
get_distance_between_positions_in_meters:A2-y
get_level_boundary:A2-y
get_operation_set_version:A1-y
get_scene_boundaries:A4-o,ac:d
get_sq_distance_between_position_heights:A2-o
get_sq_distance_between_positions:A2-y
get_sq_distance_between_positions_in_meters:A2-y
get_trigger_object_position:A2-o
is_currently_night:A6-o,k
position_get_distance_to_ground_level:A2-o
position_get_distance_to_terrain:A2-o
position_has_line_of_sight_to_position:A2-y,k
position_is_behind_position:A2-o,k
position_set_z_to_ground_level:A2-y
rest_for_hours:A2-o
rest_for_hours_interactive:A2-o,ac:d
set_physics_delta_time:A1-y
set_position_delta:A5-y
store_current_scene:A6-y
```

### 13.6 ses/müzik (9 eksik)

- **Kaynak/kapsam:** `music_set_culture`, `music_set_situation`, `play_cue_track`, `play_sound`, `play_sound_at_position`, `play_track`, `stop_all_sounds`, `stop_sound_channel`, `store_last_sound_channel`.
- **Zorluk/öncelik:** Kolay; ses çalma/çizim yok, çağrı kaydı + son kanal. Motor ses kuyruğu davranışı oyun deneyi.

```text
music_set_culture:A2-y
music_set_situation:A2-y
play_cue_track:A2-y
play_sound:A2-y
play_sound_at_position:A2-y
play_track:A2-y
stop_all_sounds:A2-y
stop_sound_channel:A2-y
store_last_sound_channel:A2-y
```

### 13.7 grafik/ışık/shader/parçacık (26 eksik)

- **Kaynak/kapsam:** Ortam ışığı/bulut/pus/yağmur/sis/skybox/postfx/shader parametreleri, `add_point_light(_to_entity)`, `rebuild_shadow_map`, `particle_system_*` (4).
- **Zorluk/öncelik:** Kolay-orta; ayar/kayıt + no-op; `particle_system_emit` `value_period` birimi belirsiz (`~`), `set_postfx` parametreleri bilinmiyor (`d`, `ac:d`) → oyun deneyi. Çizim/gölge hesabı simüle edilmez.

```text
add_point_light:A5-y
add_point_light_to_entity:A5-y
get_global_cloud_amount:A1-y
get_global_haze_amount:A1-y
get_startup_ambient_light:A6-o
get_startup_ground_ambient_light:A6-o
get_startup_sun_light:A6-o
particle_system_add_new:A5-y
particle_system_burst:A5-y
particle_system_burst_no_sync:A5-o
particle_system_emit:A5-d
rebuild_shadow_map:A6-o,~
set_fog_distance:A4-o
set_global_cloud_amount:A1-y
set_global_haze_amount:A1-y
set_postfx:A6-d,ac:d
set_rain:A4-o
set_river_shader_to_mud:A6-o
set_shader_param_float:A6-y
set_shader_param_float4:A6-y
set_shader_param_float4x4:A6-y
set_shader_param_int:A6-y
set_skybox:A6-y
set_startup_ambient_light:A6-y
set_startup_ground_ambient_light:A6-y
set_startup_sun_light:A6-y
```

### 13.8 sahne-prop deform/fizik (prop_instance_*) (7 eksik)

- **Kaynak/kapsam:** `prop_instance_deform_in_cycle_loop`, `..._in_range`, `..._to_time`, `prop_instance_get_current_deform_frame`, `..._get_current_deform_progress`, `prop_instance_intersects_with_prop_instance`, `prop_instance_set_material`.
- **Zorluk/öncelik:** Orta; deformasyon hedef/zaman ilerletme mevcut `PropInstance` kaydına eklenir (`prop_instance_animate_to_position` deseni), kesişim fizik modeli ister (anlam: poligon-poligon çifti kontrol edilemez, oyun deneyi), malzeme kaydı kolay.

```text
prop_instance_deform_in_cycle_loop:A6-y
prop_instance_deform_in_range:A6-y
prop_instance_deform_to_time:A6-y
prop_instance_get_current_deform_frame:A6-y
prop_instance_get_current_deform_progress:A6-y
prop_instance_intersects_with_prop_instance:A5-y,k
prop_instance_set_material:A6-y
```

### 13.9 spawn/savaş/sahne-konuk (49 eksik)

- **Kaynak/kapsam:** `spawn_*` (ajan/at/eşya/sahne prop/parti çevresi), `add_missile`, `remove_agent`, takviye/ziyaretçi/entry point/savaş modu/kamera/mission sonucu, savaş sayaçları (`store_*_count`, `store_troop_health`, `store_agent_hit_points`), `replace_scene_items_with_scene_props`.
- **Zorluk/öncelik:** Zor; gerçek spawn konumu/çarpışma/savaş çözümü motor sahipli. Sim için Seed + kayıt: `spawn_*` ajan/eşya listesine ekler, `remove_agent` düşer, takım/ajan sayıları kayıttan sayılır, `set_jump_entry`/entry point konumu, `set_mission_result` kayıt, kamera ayarı no-op/kayıt. `spawn_agent` anlam notu addan/tahmin (`~`), `spawn_item*`/`spawn_scene_prop` parametre ayrıntıları kitten doğrulanır; savaş sonucu formülleri oyun deneyi. V10 örnekleri için spawn'ların çökmemesi önemli.

```text
add_missile:A4-o
add_reinforcements_to_entry:A5-y
add_troop_to_site:A3-o,~
add_visitors_to_current_scene:A3-o
ai_mesh_face_group_show_hide:A4-y
all_enemies_defeated:A2-y,k
end_current_battle:A3-o,~
entry_point_get_position:A4-o
entry_point_is_auto_generated:A4-y,k
entry_point_set_position:A4-o
finish_mission:A5-y
finish_party_battle_mode:A2-o
get_battle_advantage:A4-o
get_player_agent_kill_count:A4-o
get_player_agent_no:A4-o
get_player_agent_own_troop_kill_count:A4-o
inflict_casualties_to_party_group:A4-o
is_camera_in_first_person:A1-y,k
main_hero_fallen:A2-y,k
remove_agent:A4-o
remove_troop_from_site:A3-o,~
replace_scene_items_with_scene_props:A5-y
reset_visitors:A3-o,~
set_battle_advantage:A4-o
set_camera_follow_party:A2-y
set_camera_in_first_person:A1-y
set_cheer_at_no_enemy:A6-y
set_jump_entry:A5-y
set_mission_result:A5-y
set_party_battle_mode:A2-o
set_spawn_effector_scene_prop_id:A1-y
set_spawn_effector_scene_prop_kind:A1-y
set_spawn_position:A5-o,~
set_spawn_radius:A2-o
set_visitors:A3-o,~
spawn_agent:A5-o,~
spawn_around_party:A2-y
spawn_horse:A5-y
spawn_item:A5-y
spawn_item_without_refill:A5-o
spawn_scene_prop:A5-y
start_multiplayer_mission:A1-y
store_agent_hit_points:A4-y
store_ally_count:A6-o,~
store_attacker_count:A6-o,~
store_defender_count:A6-o,~
store_enemy_count:A6-o,~
store_friend_count:A6-o,~
store_troop_health:A6-y
```

### 13.10 görev/karşılaşma/not/başarım (34 eksik)

- **Kaynak/kapsam:** Not ekleme (`add_*_note_from_dialog/sreg` 10), XP/altın (`add_xp_*`, `add_gold_as_xp`), görev (`check_quest_finished`, `setup_quest_giver/text`, `store_quest_*`, `store_partner_quest`), karşılaşma (`encounter_attack`, `leave_encounter`, `start_*_conversation`, `set/store_encountered_party`, `entering_town`, `encountered_party_is_attacker`), başarım (`get/set_achievement_stat`, `unlock_achievement`), `race_completed_by_player`.
- **Zorluk/öncelik:** Kolay-orta; notlar 8 yuva + değer 1 görünürlük kuralı (`A*`), XP/altın hedef asker/parti, görev bayrak/veri. `setup_quest_text`/`setup_quest_giver` adından (`~`), `check_quest_finished` kanıtsız çift (`finished` vs `concluded` ayrımı kit/anlamda net değil — `coverage_classes.rs` STOP notu) → oyun deneyi/tahmin; karşılaşma geçişleri motor harita durumu ister.

```text
add_faction_note_from_dialog:A3-o
add_faction_note_from_sreg:A3-o
add_gold_as_xp:A2-y
add_info_page_note_from_dialog:A3-o
add_info_page_note_from_sreg:A3-o
add_party_note_from_dialog:A3-o
add_party_note_from_sreg:A3-o
add_quest_note_from_dialog:A3-o
add_quest_note_from_sreg:A3-o
add_troop_note_from_dialog:A3-o
add_troop_note_from_sreg:A3-o
add_xp_as_reward:A2-y
add_xp_to_troop:A2-y
check_quest_finished:A1-y,k
encounter_attack:A3-o,~
encountered_party_is_attacker:A1-y,k
entering_town:A1-o,k
get_achievement_stat:A1-y
leave_encounter:A3-o,~
race_completed_by_player:A2-y,k
set_achievement_stat:A1-y
set_encountered_party:A6-d,~
setup_quest_giver:A3-o,~
setup_quest_text:A3-o,~
start_encounter:A3-o,~
start_map_conversation:A2-o
start_mission_conversation:A5-y
store_encountered_party:A6-o
store_encountered_party2:A6-o,~
store_partner_quest:A6-o,ac:d
store_quest_item:A6-y,ac:d
store_quest_number:A6-y
store_quest_troop:A6-y,ac:d
unlock_achievement:A1-y
```

### 13.11 parti/asker/ekonomi-stok yardımcıları (önek dışı) (58 eksik)

- **Kaynak/kapsam:** Önek dışı parti/asker/eşya yardımcıları: `add_companion_party`, `add_gold_to_party`, `disable/enable/heal_party`, `hero_can_join*`, `main_party_has_troop`, `remove_*` (parti/asker/esir), `distribute_party_among_party_group`, `troops_can_join*`, `store_num_parties_*`, `store_party_size*`, `store_troop_count_*`, `store_troop_kind_count`, `store_troop_value`, `store_attribute_level`/`skill_level`/`proficiency_level`, `store_faction_of_party`, `store_distance_to_party_from_party`, `store_free_inventory_capacity`, `store_num_free*(Prisoner)Stacks`, `store_item_kind_count`/`value`, fiyat/stok (`reset_price_rates`, `set_price_rate_for_item*`, `set_merchandise_*`, `set_item_probability_in_merchandise`, `reset_item_probabilities`), rastgele seçimler (`store_random_*`, `store01_random_parties_in_range`), `set_party_creation_random_limits`, `set_mercenary_source_party`, `class_*`.
- **Zorluk/öncelik:** Kolay-orta; sayaç/özellik/kapasite okumaları kayıttan; `store_random_*` tohumlu RNG ve kit dağılımı (oyun deneyi olmadan dağılım uydurulmaz; torbayı belgele veya `tahmin` işaretle). `set_item_probability_in_merchandise` `ac:?` (`bilinmeyen: itm_id`) → oyun deneyi; `hero_can_join*`/`can_join*` anlam notu zayıf; fiyat/ticaret formülleri kanıt ister. `class_*` anlam zayıf ama kayıt/yoksay kolay.

```text
add_companion_party:A3-o,ac:d,~
add_gold_to_party:A2-y
class_is_listening_order:A4-y,k
class_set_name:A4-o
disable_party:A3-o,~
distribute_party_among_party_group:A4-y
enable_party:A3-o,~
heal_party:A3-o,~
hero_can_join:A1-y,k,ac:d
hero_can_join_as_prisoner:A1-y,k,ac:d
main_party_has_troop:A1-y,k
remove_member_from_party:A3-o
remove_party:A3-y
remove_regular_prisoners:A3-o,~
remove_troops_from_companions:A3-o,~
remove_troops_from_prisoners:A3-o,~
reset_item_probabilities:A3-o,~
reset_price_rates:A3-y
set_item_probability_in_merchandise:A3-o,ac:d,ac:?,~
set_mercenary_source_party:A3-y
set_merchandise_max_value:A3-o,~
set_merchandise_modifier_quality:A3-y
set_party_creation_random_limits:A2-o
set_price_rate_for_item:A3-o
set_price_rate_for_item_type:A3-o
store01_random_parties_in_range:A6-y
store_attribute_level:A5-y,k
store_distance_to_party_from_party:A6-o,~
store_faction_of_party:A6-y
store_free_inventory_capacity:A5-y,k
store_item_kind_count:A5-y,k
store_item_value:A6-y
store_num_free_prisoner_stacks:A5-y,k
store_num_free_stacks:A5-y,k
store_num_parties_created:A6-y
store_num_parties_destroyed:A6-y
store_num_parties_destroyed_by_player:A6-y
store_num_parties_of_template:A6-y
store_num_regular_prisoners:A5-y,k
store_partner_faction:A6-o
store_party_size:A5-y,k
store_party_size_wo_prisoners:A5-y,k
store_proficiency_level:A6-o
store_random_armor:A6-o
store_random_equipment:A6-o
store_random_horse:A6-o
store_random_party_in_range:A6-o
store_random_party_of_template:A6-y,k
store_random_quest_in_range:A6-o
store_random_troop_to_capture:A6-o
store_random_troop_to_raise:A6-o,ac:d
store_skill_level:A5-y,k
store_troop_count_companions:A5-y,k
store_troop_count_prisoners:A5-y,k
store_troop_kind_count:A5-d,k
store_troop_value:A6-o
troops_can_join:A1-o,k,ac:d
troops_can_join_as_prisoner:A1-o,k,ac:d
```

## 14. Açık kalanlar ve oyun deneyi

- **Anlam güveni düşük (`d`, 12):** `agent_get_time_elapsed_since_removed`, `auto_set_meta_mission_at_end_commited`, `particle_system_emit`, `party_join`, `party_join_as_prisoner`, `party_set_extra_icon`, `scene_prop_enable_after_time`, `set_encountered_party`, `set_passage_menu`, `set_postfx`, `store_troop_kind_count`, `str_encode_url`.
- **`aciklama` güveni düşük (`ac:d`, 34):** `add_companion_party`, `agent_get_class`, `agent_get_entry_no`, `agent_is_in_special_mode`, `agent_is_routed`, `agent_set_attached_scene_prop_y`, `auto_set_meta_mission_at_end_commited`, `ban_player_using_saved_ban_info`, `change_screen_quit`, `disable_menu_option`, `get_scene_boundaries`, `hero_can_join`, `hero_can_join_as_prisoner`, `map_free`, `multiplayer_set_my_troop`, `party_can_join`, `party_can_join_as_prisoner`, `party_can_join_party`, `party_prisoner_stack_get_troop_dna`, `party_stack_get_troop_dna`, `player_set_team_no`, `player_set_troop_id`, `rest_for_hours_interactive`, `scene_prop_has_agent_on_it`, `set_item_probability_in_merchandise`, `set_postfx`, `store_partner_quest`, `store_quest_item`, `store_quest_troop`, `store_random_troop_to_raise`, `team_set_bot_death_count`, `team_set_bot_kill_count`, `troops_can_join`, `troops_can_join_as_prisoner`.
- **`ac:?` (1):** `set_item_probability_in_merchandise` (`bilinmeyen: itm_id`).
- **Tahmin/oyun deneyi işareti (`~`, 78):** listelerde `~` taşıyan satırlar; anlam notu işlevin addan/tahminden çıkarıldığını veya yorumun parametreyi doğrulamadığını söyler. Örnek: `party_join`, `party_join_as_prisoner`, `shuffle_range`, `spawn_agent`, `setup_quest_text`, `str_encode_url` (`d`).
- **Bağımsız opcode yorumlayıcısı yok:** 737 işlemin hiçbiri bu envanterde oyunla doğrulanmış sayılmaz; V02–V09 her işlem için `kit-meta/anlam` + `kit-meta/easy/ops.json` imzasına dayanır, motor fiziği/çizimi/zamanı/AI'si için `tahmin` veya oyun deneyi gerekir. `coverage_classes.rs:4` baş yorumu hâlâ eski 199/196 sayısını söylüyor (belge bayatlığı; kod 326 sınıflı + 1 sim-only).
- **Kit dışı/takma adlar:** `neq`, `lt`, `le` takma ad; `str_store_result_string` yalnız-sim; `neg` ve `this_or_next` kit native listesinde görünse de çağrılabilir işlem değil önek bayrağıdır (§12).
