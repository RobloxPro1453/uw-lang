# S1 anlam — bölüm 9-11 (T-186)

Girdi: `docs/meclis/v2/STRES_LND.md:171-216` — 32 satır (9.1-9.10, 10.1-10.11, 11.1-11.11).
İşlem adları `kit-meta/easy/ops.json`'dan (easy <- native); `header_operations.py:N` o işlemin kit satırı.
`native betik:` = kit `module_scripts.py` aralığı (satır aralıkları `kit-meta/anlam/girdi/scripts-*.json`'dan).
`mod ornegi:` = `warband-opensource-mods/mods/` içinden okunmuş gerçek satır. Uydurma yok; doğrulanamayan
alan `guven: dusuk` + `not:` ile işaretlendi. Her satır en çok ~25 satırdır.

### 9.1 Sürüm ve fantastik zindan özelliklerinin doğrulanmış sınırı

- **islemler:** yok — bu satır mekanik değil, sürüm/kapsam notu (`STRES_LND.md:175`).
- **native betik:** — (uygulanacak betik yok)
- **slot:** —
- **mod ornegi:** yok — kapsam notu; kod karşılığı aranmaz.
- **not:** `guven: dusuk` — satır davranış değil, doğrulama sınırı anlatıyor.
- **zorluk:** kolay — sürüm notu, kod gerektirmez.

### 9.2 İlk mücevher mağarasına giriş ve görev zinciri

- **islemler:** `quest.start` <- `start_quest` (`header_operations.py:549`), `quest.complete` <- `complete_quest` (:550), `quest.slot` <- `quest_set_slot` (:245), `quest.slot` <- `quest_get_slot` (:258), `game.quest_progression` <- `set_quest_progression` (:555)
- **native betik:** `game_start` (`module_scripts.py:31-904`) görevleri kurar; `game_event_party_encounter` (`module_scripts.py:2953-3080`) karşılaşmayı menüye çevirir.
- **slot:** `slot_quest_current_state` (`module_constants.py:1084`; yazan `module_dialogs.py:3326` `quest_set_slot`).
- **mod ornegi:** mod 15 `Module_system 1.134/module_game_menus.py:64` `$current_startup_quest_phase` ile menü dalı; :69 `jump_to_menu` ile geçiş.
- **zorluk:** orta — görev durumu + mağara sahnesi + menü geçişi birlikte kurulmalı.

### 9.3 Mağaradaki sahneli boss odası: özel düşmanlar, ışık/ateş nesneleri ve mücevher

- **islemler:** `agent.spawn` <- `spawn_agent` (`header_operations.py:1009`), `pos.spawn` <- `set_spawn_position` (:1007), `prop.slot` <- `scene_prop_set_slot` (:249), `prop.visibility` <- `scene_prop_set_visibility` (:903), `prop.hit_points` <- `scene_prop_set_hit_points` (:904), `particle_system.burst` <- `particle_system_burst` (:1005)
- **native betik:** kit doğum tetiği örneği `common_battle_init_banner` (`module_mission_templates.py:663-668`: `ti_on_agent_spawn` -> `store_trigger_param_1` -> `agent_get_troop_id`).
- **slot:** prop slotu için kit'te tanımlı bir `slot_scene_prop_*` adı doğrulanmadı; `guven: dusuk` — kendi slotunu mod tanımlamalı.
- **mod ornegi:** mod 17 `pbod_mission_templates.py:45` `ti_on_agent_spawn` + `store_trigger_param_1` ile her doğan ajanı işaretler.
- **zorluk:** zor — sahne propları + ajan doğumu + parçacık efekti aynı sahnede yönetilir.

### 9.4 Troll/cave beast çeşitleri ve ölümsüz düşmanlar

- **islemler:** `agent.hit_points` <- `agent_set_hit_points` (`header_operations.py:784`), `agent.no_death_knock_down_only` <- `agent_set_no_death_knock_down_only` (:800), `agent.speed_modifier` <- `agent_set_speed_modifier` (:1128)
- **native betik:** `cf_reinforce_party` (`module_scripts.py:21381-21444`) savaşta parti takviyesi; `party_give_xp_and_gold` (`module_scripts.py:15198-15255`) ödül dağıtımı.
- **slot:** — (can/ölüm doğrudan ajan işlemleriyle; slot gerekmez)
- **mod ornegi:** mod 17 `pbod_mission_templates.py:51-52` `try_for_agents` + `agent_is_alive` + `agent_slot_ge` ile ajanları tarar.
- **zorluk:** orta — can/ölüm ayarları hazır işlemlerle yapılır, yeni düşman davranışı yazılır.

### 9.5 Gizlilik, görünmezken saldırı ve deneyim bonusu

- **islemler:** `agent.ai_set_aggressiveness` <- `agent_ai_set_aggressiveness` (`header_operations.py:820`), `agent.slot` <- `agent_set_slot` (:244) / `agent_get_slot` (:257), `party.add_xp_as_reward` <- `add_xp_as_reward` (:1064), `agent.force_rethink` <- `agent_force_rethink` (:799)
- **native betik:** `game_event_party_encounter` (`module_scripts.py:2953-3080`) savaş/karşılaşma akışı.
- **slot:** `agent.slot` ile ajan başına gizlilik durumu; örnek tanım `slot_agent_arena_team_set` (`module_constants.py:67`, yazan `module_mission_templates.py:1266`).
- **mod ornegi:** mod 17 `pbod_mission_templates.py:18` `agent_set_slot` ile `slot_agent_horse` yazımı (ajan başına durum tutma).
- **motor siniri adayi:** kit işlem listesinde görünmezlik işlemi yok — `kit-meta/easy/ops.json` içinde `invisib` desenli tek kayıt bulunmadı (tarama). Görünmezlik motor tarafında yok sayılmalı.
- **zorluk:** zor — görünmezlik motor desteği yok; AI ve görsel hile ile taklit edilir.

### 9.6 Ek/gizli zindan ve zindan keşfi yapısı

- **islemler:** `scene.slot` <- `scene_set_slot` (`header_operations.py:242`) / `scene_get_slot` (:255), `quest.slot` <- `quest_set_slot` (:245), `quest.start` <- `start_quest` (:549)
- **native betik:** `game_start` (`module_scripts.py:31-904`) dünya ve görev kurgusunu başlatır.
- **slot:** `slot_quest_current_state` (`module_constants.py:1084`; yazan `module_dialogs.py:3326`).
- **mod ornegi:** yok — `guven: dusuk`, bu satır için doğrulanmış mod satırı bulunamadı (arama aracı mod klasöründe çalışmıyor).
- **zorluk:** orta — iş çoğunlukla sahne ve görev verisi; kod az.

### 9.7 Karanlık düşman birliklerinin ilerleyen karşılaşma zinciri

- **islemler:** `party.spawn_around` <- `spawn_around_party` (`header_operations.py:1100`), `party.add_members` <- `party_add_members` (:651), `party.slot` <- `party_set_slot` (:240) / `party_get_slot` (:253)
- **native betik:** `cf_reinforce_party` (`module_scripts.py:21381-21444`); `game_event_party_encounter` (`module_scripts.py:2953-3080`).
- **slot:** `slot_party_ai_object` (`module_constants.py:233`) parti AI hedefi.
- **mod ornegi:** mod 15 `Module_system 1.134/module_simple_triggers.py:44` `party_set_position` ile partiyi haritada taşır.
- **zorluk:** orta — zincir, script + simple trigger + parti işlemleriyle kurulur.

### 9.8 Inquisitor/Hel ve özel boss saldırıları

- **islemler:** `agent.attack_action` <- `agent_set_attack_action` (`header_operations.py:813`), `agent.defend_action` <- `agent_set_defend_action` (:814), `agent.animation` <- `agent_set_animation` (:808), `agent.damage_modifier` <- `agent_set_damage_modifier` (:1124), `agent.wielded_item` <- `agent_set_wielded_item` (:816)
- **native betik:** `cf_reinforce_party` (`module_scripts.py:21381-21444`) boss savaşında takviye akışı.
- **slot:** — (saldırı/savunma doğrudan ajan işlemleriyle verilir)
- **mod ornegi:** mod 17 `pbod_mission_templates.py:31-39` `shield_bash`: `game.key_is_down` (`gk_defend`) + `key_clicked` + `call_script` ile özel savaş hareketi.
- **zorluk:** zor — animasyon ve saldırı sırası elle verilir; motor dövüş AI'sı ezilir.

### 9.9 Diğer özel karşılaşmalar: Black Khergits, Nabaer ve Chapter I sonundaki karanlık kuvvetler

- **islemler:** `party.spawn_around` <- `spawn_around_party` (`header_operations.py:1100`), `party.flags` <- `party_set_flags` (:643), `faction.slot` <- `faction_set_slot` (:241) / `faction_get_slot` (:254), `game.relation` <- `set_relation` (:543)
- **native betik:** `game_event_party_encounter` (`module_scripts.py:2953-3080`).
- **slot:** `faction.slot` (`header_operations.py:241`) ile taraf durumu.
- **mod ornegi:** mod 15 `Module_system 1.134/module_simple_triggers.py:68` `faction_set_note_available` ile fraksiyon notlarını gizler.
- **zorluk:** orta — parti/fraksiyon verisi + karşılaşma menüsü birlikte.

### 9.10 Kayıt, varyant ve karşılaşma belirsizlikleri

- **islemler:** yok — kapsam/belirsizlik notu (`STRES_LND.md:184`).
- **native betik:** —
- **slot:** —
- **mod ornegi:** mod 17 `pbod_simple_triggers.py:49` "Native savegame compatiblity" yorumu: eski kayıt uyumu kodla değil veri düzeninde aranıyor.
- **not:** `guven: dusuk` — satır mekanik değil, belirsizlik kaydı.
- **zorluk:** kolay — not; kod yok.

### 10.1 Karakter yaratımı: soru-cevap ve başlangıç istatistikleri

- **islemler:** `troop.raise_attribute` <- `troop_raise_attribute` (`header_operations.py:604`), `troop.raise_skill` <- `troop_raise_skill` (:605), `game.show_messages` <- `set_show_messages` (:1107)
- **native betik:** `game_start` (`module_scripts.py:31-904`) oyuncu ve dünya kurulumunu yapar.
- **slot:** — (başlangıç istatistikleri doğrudan troop alanlarına yazılır)
- **mod ornegi:** mod 15 `Module_system 1.134/module_game_menus.py:64` `$current_startup_quest_phase` ile koşullu başlangıç menüsü; :69 `jump_to_menu`.
- **zorluk:** orta — soru-cevap menüleri ve istatistik yazımı çok sayıda dala ayrılır.

### 10.2 Beceri tavanları ve ekipmanla güçlenme

- **islemler:** `troop.raise_skill` <- `troop_raise_skill` (`header_operations.py:605`), `troop.raise_proficiency` <- `troop_raise_proficiency` (:606), `troop.raise_proficiency_linear` <- `troop_raise_proficiency_linear` (:607), `troop.inventory_slot_modifier` <- `troop_get_inventory_slot_modifier` (:628) / `troop_set_inventory_slot_modifier` (:630)
- **native betik:** `game_get_skill_modifier_for_troop` (`module_scripts.py:13959-14011`) ekipman kaynaklı beceri değiştiricilerini toplar; `get_max_skill_of_player_party` (`module_scripts.py:33808-33828`).
- **slot:** `troop.slot` <- `troop_set_slot` (`header_operations.py:239`) ile tavan değeri saklanabilir.
- **mod ornegi:** yok — `guven: dusuk`, doğrulanmış mod satırı yok.
- **motor siniri adayi:** normal `troop_raise_proficiency` "weapon master skill" ile sınırlı; doğrusal sürüm bu sınırı atlıyor (kanıt: `kit-meta/easy/ops.json:6239` doc satırı).
- **zorluk:** orta — tavanlar mevcut işlemlerle yazılır, ekipman etkisi ayrıca hesaplanır.

### 10.3 Eşya kristali, dövme ve geri alma

- **islemler:** `troop.inventory_slot_modifier` <- `troop_get_inventory_slot_modifier` (`header_operations.py:628`) / `troop_set_inventory_slot_modifier` (:630), `troop.inventory_slot` <- `troop_set_inventory_slot` (:629), `item.slot` <- `item_set_slot` (:246) / `item_get_slot` (:259)
- **native betik:** `game_get_skill_modifier_for_troop` (`module_scripts.py:13959-14011`); eşya sayımı için `get_troop_item_amount` çağırır (`kit-meta/anlam/girdi/scripts-09.json:178-180`).
- **slot:** `slot_item_amount_available` (`module_constants.py:21`).
- **mod ornegi:** yok — `guven: dusuk`, doğrulanmış mod satırı yok.
- **motor siniri adayi:** modifier listesi derleme zamanında sabit — `header_item_modifiers.py:1-89` yalnız `imod_*` sabitlerini tanımlar; çalışma anında yeni modifier üretilemez.
- **zorluk:** orta — seviye mevcut imod veya item slotu ile tutulur; geri alma için eskisi saklanır.

### 10.4 HUD, Battle Cry (savaş narası) ve durum göstergeleri

- **islemler:** `presentation.duration` <- `presentation_set_duration` (`header_operations.py:902`), `game.show_messages` <- `set_show_messages` (:1107), `agent.hit_points` <- `store_agent_hit_points` (:782), `key.clicked` <- `key_clicked` (:71)
- **native betik:** yok — HUD sunum (presentation) tarafında; bu satır için doğrulanmış kit script'i bulunamadı, `guven: dusuk`.
- **slot:** `agent.slot` <- `agent_set_slot` (`header_operations.py:244`) ile ajan durumu.
- **mod ornegi:** mod 17 `pbod_game_menus.py:11` `start_presentation` ("prsnt_prebattle_custom_divisions").
- **zorluk:** orta — presentation + overlay + tuş dinleme birlikte kurulur.

### 10.5 Mod ayarları, kısayollar ve harita hareketi durumu

- **islemler:** `key.clicked` <- `key_clicked` (`header_operations.py:71`), `key.is_down` <- `key_is_down` (:70), `game.key_clicked` <- `game_key_clicked` (:73), `game.key_is_down` <- `game_key_is_down` (:72), `game.show_messages` <- `set_show_messages` (:1107), `party.slot` <- `party_set_slot` (:240) / `party_get_slot` (:253)
- **native betik:** yok — ayar/kısayol menü verisiyle taşınır; script doğrulanmadı, `guven: dusuk`.
- **slot:** `slot_party_ai_object` (`module_constants.py:233`).
- **mod ornegi:** mod 17 `pbod_mission_templates.py:34-35` `game_key_is_down(gk_defend)` + `key_clicked("$key_special_3")`.
- **zorluk:** kolay — tuş işlemleri hazır, ayar sadece bayrak olarak saklanır.

### 10.6 Taktik puanları ve harita taktikleri

- **islemler:** `agent.ai_set_aggressiveness` <- `agent_ai_set_aggressiveness` (`header_operations.py:820`), `party.flags` <- `party_set_flags` (:643), `party.slot` <- `party_set_slot` (:240)
- **native betik:** `cf_reinforce_party` (`module_scripts.py:21381-21444`).
- **slot:** `slot_party_ai_object` (`module_constants.py:233`) parti AI hedefi.
- **mod ornegi:** mod 17 `pbod_mission_templates.py:50-55` `try_for_agents` + `agent_slot_ge`/`agent_get_slot`/`agent_set_division` ile bölük takibi.
- **zorluk:** orta — taktik puanı kendi slotunda tutulur, savaş başında AI'ya çevrilir.

### 10.7 Yoldaş gelişimi, ilişki ve partiye özel ilerleme

- **islemler:** `troop.raise_skill` <- `troop_raise_skill` (`header_operations.py:605`), `troop.slot` <- `troop_set_slot` (:239) / `troop_get_slot` (:252), `game.relation` <- `set_relation` (:543), `party.add_members` <- `party_add_members` (:651)
- **native betik:** `get_max_skill_of_player_party` (`module_scripts.py:33808-33828`).
- **slot:** `slot_troop_2ary_morality_speech` (`module_constants.py:864`; okuyan `module_dialogs.py:4242`).
- **mod ornegi:** yok — `guven: dusuk`, doğrulanmış mod satırı yok.
- **zorluk:** orta — yoldaş başına beceri ve ilişki durumu ayrı ayrı yazılır.

### 10.8 Ana görev eşikleri, ödüller ve Chapter I sonu

- **islemler:** `quest.start` <- `start_quest` (`header_operations.py:549`), `quest.complete` <- `complete_quest` (:550), `quest.succeed` <- `succeed_quest` (:551), `quest.fail` <- `fail_quest` (:552), `quest.cancel` <- `cancel_quest` (:553), `quest.slot` <- `quest_set_slot` (:245), `party.add_xp_as_reward` <- `add_xp_as_reward` (:1064)
- **native betik:** `party_give_xp_and_gold` (`module_scripts.py:15198-15255`) ödül dağıtımı.
- **slot:** `slot_quest_expiration_days` (`module_constants.py:1097`; yazan `module_dialogs.py:3237`).
- **mod ornegi:** yok — `guven: dusuk`, doğrulanmış mod satırı yok.
- **zorluk:** orta — eşikler quest slotlarında tutulur, ödül ayrı dağıtılır.

### 10.9 Yan görev ödülleri, turnuvalar ve kilitli etkinlikler

- **islemler:** `quest.start` <- `start_quest` (`header_operations.py:549`), `party.add_xp_as_reward` <- `add_xp_as_reward` (:1064), `party.add_members` <- `party_add_members` (:651)
- **native betik:** `fill_tournament_participants_troop` (`module_scripts.py:35148-35219`), `get_num_tournament_participants` (`module_scripts.py:35220-35231`), `add_tournament_participant` (`module_scripts.py:35252-35265`).
- **slot:** `slot_quest_dont_give_again_period` (`module_constants.py:1098`; yazan `module_simple_triggers.py:3171`).
- **mod ornegi:** yok — `guven: dusuk`, doğrulanmış mod satırı yok.
- **zorluk:** orta — turnuva scriptleri hazır; ödül ve kilit bağlama işi kalıyor.

### 10.10 Clue zinciri, Secret Scroll ve özel beceri açılımı

- **islemler:** `item.slot` <- `item_set_slot` (`header_operations.py:246`) / `item_get_slot` (:259), `quest.slot` <- `quest_set_slot` (:245) / `quest_get_slot` (:258), `troop.raise_skill` <- `troop_raise_skill` (:605)
- **native betik:** `game_get_skill_modifier_for_troop` (`module_scripts.py:13959-14011`).
- **slot:** item slotu ile parşömen işaretlenir; tanımlı örnek `slot_item_amount_available` (`module_constants.py:21`).
- **mod ornegi:** yok — `guven: dusuk`, doğrulanmış mod satırı yok.
- **zorluk:** orta — ipucu sırası item/quest slotlarında tutulur.

### 10.11 Işık/Karanlık rota dalları ve rota kilitli training

- **islemler:** `quest.slot` <- `quest_set_slot` (`header_operations.py:245`) / `quest_get_slot` (:258), `quest.start` <- `start_quest` (:549), `game.relation` <- `set_relation` (:543), `party.slot` <- `party_set_slot` (:240)
- **native betik:** `game_start` (`module_scripts.py:31-904`).
- **slot:** `slot_quest_current_state` (`module_constants.py:1084`; yazan `module_dialogs.py:3326`).
- **mod ornegi:** yok — `guven: dusuk`, doğrulanmış mod satırı yok.
- **zorluk:** orta — rota seçimi bir durum makinesi olarak veriyle kurulur.

### 11.1 Sürüm kimliği ve varyant sınırı

- **islemler:** yok — kapsam/sürüm notu, mekanik değil (`STRES_LND.md:206`).
- **native betik:** —
- **slot:** —
- **mod ornegi:** mod 17 `pbod_simple_triggers.py:43-55` `modmerge`: sürüm tetiği boş bir simple trigger'ın yerine geçer; :49 yorumu "Native savegame compatiblity".
- **not:** `guven: dusuk` — satır mekanik tarif etmiyor.
- **zorluk:** kolay — not; kod yok.

### 11.2 Öykü-yan görev dalları, ipucu zinciri ve gizli parşömen

- **islemler:** `quest.start` <- `start_quest` (`header_operations.py:549`), `quest.complete` <- `complete_quest` (:550), `quest.slot` <- `quest_set_slot` (:245) / `quest_get_slot` (:258), `item.slot` <- `item_set_slot` (:246) / `item_get_slot` (:259)
- **native betik:** `game_event_party_encounter` (`module_scripts.py:2953-3080`) karşılaşmayı menüye çevirir.
- **slot:** `slot_quest_convince_value` (`module_constants.py:1093`; yazan `module_dialogs.py:10023`).
- **mod ornegi:** mod 15 `Module_system 1.134/module_game_menus.py:64` görev fazına göre menü dalı.
- **zorluk:** orta — dallar quest slotları ve menü koşullarıyla kurulur.

### 11.3 Özel beceriler, enerji ve savaş içi beceri kullanımı

- **islemler:** `agent.slot` <- `agent_set_slot` (`header_operations.py:244`) / `agent_get_slot` (:257), `agent.speed_modifier` <- `agent_set_speed_modifier` (:1128), `agent.damage_modifier` <- `agent_set_damage_modifier` (:1124), `key.clicked` <- `key_clicked` (:71), `key.is_down` <- `key_is_down` (:70)
- **native betik:** yok — savaş içi yetenek kit script'lerinde değil, mission template tetiklerinde; örnek doğum tetiği `module_mission_templates.py:663-668`.
- **slot:** `agent.slot` ile enerji sayacı; tanımlı örnek `slot_agent_arena_team_set` (`module_constants.py:67`).
- **mod ornegi:** mod 17 `pbod_mission_templates.py:31-39` `shield_bash`: `game_key_is_down` + `key_clicked` + `call_script` ile özel savaş yeteneği.
- **motor siniri adayi:** tuş kontrolü kare bazlı — `key_is_down` açıklaması "fails if the key is not currently down" (`kit-meta/easy/ops.json:430`); savaş içi yeteneği her karede elle kontrol etmek gerekir.
- **zorluk:** zor — motor dövüş döngüsüne tuş + script ile karışılır.

### 11.4 Dünya haritasında gizlenme, hızlı yürüyüş ve taktik hamleler

- **islemler:** `party.disable` <- `disable_party` (`header_operations.py:529`), `party.enable` <- `enable_party` (:530), `party.icon` <- `party_set_icon` (`kit-meta/easy/ops.json:7523`), `party.flags` <- `party_set_flags` (:643), `party.slot` <- `party_set_slot` (:240)
- **native betik:** `game_event_party_encounter` (`module_scripts.py:2953-3080`).
- **slot:** `slot_party_ai_object` (`module_constants.py:233`).
- **mod ornegi:** mod 15 `Module_system 1.134/module_simple_triggers.py:44` `party_set_position`; :64 `disable_party("p_test_scene")` ("fix for hiding test_scene in older savegames").
- **motor siniri adayi:** "haritada gizli ama var" durumu için hazır işlem yok — kit işlem listesinde `set_party_visibility` eşleşmesi bulunmadı (`kit-meta/easy/ops.json` taraması); `disable_party` partiyi tamamen kapatır.
- **zorluk:** orta — harita durumu işlemleri hazır, bayrak düzeni moda kalır.

### 11.5 Kristalle silah/zırh güçlendirme ve tersine çevirme

- **islemler:** `troop.inventory_slot_modifier` <- `troop_get_inventory_slot_modifier` (`header_operations.py:628`) / `troop_set_inventory_slot_modifier` (:630), `troop.inventory_slot` <- `troop_set_inventory_slot` (:629), `item.slot` <- `item_set_slot` (:246)
- **native betik:** `game_get_skill_modifier_for_troop` (`module_scripts.py:13959-14011`).
- **slot:** item slotu ile kristal seviyesi; tanımlı örnek `slot_item_amount_available` (`module_constants.py:21`).
- **mod ornegi:** yok — `guven: dusuk`, doğrulanmış mod satırı yok.
- **motor siniri adayi:** eşya modifier listesi `header_item_modifiers.py:1-89` içinde sabit `imod_*` değerleri; çalışma anında yeni modifier üretilemez.
- **zorluk:** orta — yükseltme imod ile, geri alma için eski imod saklanarak yapılır.

### 11.6 Yoldaş/asker yönetimi, otomatik ganimet ve satış

- **islemler:** `party.add_members` <- `party_add_members` (`header_operations.py:651`), `party.remove_members` <- `party_remove_members` (:657), `party.num_prisoners` <- `party_get_num_prisoners` (:642), `troop.add_item` <- `troop_add_item` (`kit-meta/easy/ops.json:6286`)
- **native betik:** `party_give_xp_and_gold` (`module_scripts.py:15198-15255`), `upgrade_hero_party` (`module_scripts.py:33829-33838`).
- **slot:** `slot_item_amount_available` (`module_constants.py:21`) ile envanter sayımı.
- **mod ornegi:** yok — `guven: dusuk`, doğrulanmış mod satırı yok.
- **zorluk:** orta — ganimet/satış döngüsü parti ve envanter işlemleriyle yazılır.

### 11.7 Küçük arayüz ve savaş/ekonomi kolaylıkları

- **islemler:** `game.show_messages` <- `set_show_messages` (`header_operations.py:1107`), `presentation.duration` <- `presentation_set_duration` (:902), `party.add_xp_as_reward` <- `add_xp_as_reward` (:1064)
- **native betik:** `party_give_xp_and_gold` (`module_scripts.py:15198-15255`).
- **slot:** —
- **mod ornegi:** mod 17 `pbod_game_menus.py:11` `start_presentation`.
- **zorluk:** kolay — mevcut sunum ve mesaj işlemleri yeterli.

### 11.8 Mahkûm saklama, kaçma ve görev ekonomisi

- **islemler:** `party.add_prisoners` <- `party_add_prisoners` (`header_operations.py:652`), `party.force_add_prisoners` <- `party_force_add_prisoners` (:655), `party.remove_prisoners` <- `party_remove_prisoners` (:658), `party.num_prisoners` <- `party_get_num_prisoners` (:642), `party.free_prisoners_capacity` <- `party_get_free_prisoners_capacity` (`kit-meta/easy/ops.json:7009`)
- **native betik:** `party_remove_all_prisoners` (`module_scripts.py:15422-15440`), `party_add_party_prisoners` (`module_scripts.py:15463-15482`), `party_prisoners_add_party_companions` (`module_scripts.py:15483-15502`).
- **slot:** `party.slot` <- `party_set_slot` (`header_operations.py:240`) ile kaçış sayacı.
- **mod ornegi:** mod 15 `Module_system 1.134/module_simple_triggers.py:66` `party_set_slot` (parti durumu yazımı).
- **zorluk:** orta — kaçma olayı trigger + parti işlemleriyle kurulur.

### 11.9 Görev sahneleri, tuzaklar, at pazarı ve turnuva etkileşimleri

- **islemler:** `prop.slot` <- `scene_prop_set_slot` (`header_operations.py:249`) / `scene_prop_get_slot` (:262), `prop.hit_points` <- `scene_prop_set_hit_points` (:904), `prop.visibility` <- `scene_prop_set_visibility` (:903), `quest.slot` <- `quest_set_slot` (:245)
- **native betik:** `fill_tournament_participants_troop` (`module_scripts.py:35148-35219`), `add_tournament_participant` (`module_scripts.py:35252-35265`).
- **slot:** prop slotu için kit'te tanımlı `slot_scene_prop_*` adı doğrulanmadı; `guven: dusuk`.
- **mod ornegi:** yok — `guven: dusuk`, doğrulanmış mod satırı yok.
- **zorluk:** zor — sahne propları + turnuva scriptleri + menü etkileşimi birlikte.

### 11.10 Dünya, birlikler, özel eşyalar ve görsel/işitsel sunum

- **islemler:** `play.sound` <- `play_sound` (`kit-meta/easy/ops.json:3113`), `particle_system.burst` <- `particle_system_burst` (:10413), `troop.add_item` <- `troop_add_item` (:6286), `item.slot` <- `item_set_slot` (`header_operations.py:246`)
- **native betik:** `game_start` (`module_scripts.py:31-904`).
- **slot:** `slot_item_amount_available` (`module_constants.py:21`).
- **mod ornegi:** yok — `guven: dusuk`, doğrulanmış mod satırı yok.
- **zorluk:** orta — veri (birlik/eşya/ses) ağırlıklı, kodu az.

### 11.11 Chapter II, Specials ve Halloween varyantlarında kalan benzer görünümlü mekanikler

- **islemler:** yok — kapsam/varyant notu (`STRES_LND.md:216`).
- **native betik:** —
- **slot:** —
- **mod ornegi:** mod 17 `pbod_simple_triggers.py:49` "Native savegame compatiblity" — varyant/sürüm farkı veri düzeninde tutuluyor.
- **not:** `guven: dusuk` — satır mekanik tarif etmiyor.
- **zorluk:** kolay — not; kod yok.
