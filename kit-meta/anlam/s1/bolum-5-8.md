# S1 anlam — bölüm 5-8 (yoldaşlar · eşyalar · harita/krallık · sahne/sinematik)

Kaynak satırlar: `docs/meclis/v2/STRES_LND.md:117-125` (5.1-5.9), `:131-140` (6.1-6.10), `:146-156` (7.1-7.11),
`:162-169` (8.1-8.8). Rapor dosyaları (`mekanik-0N.md`) depoda yok; yalnız satır başlığı ve "Yer" bilgisi kullanıldı.

Kısaltmalar (hepsi doğrulandı):
`ops.json` = `kit-meta/easy/ops.json` (kolay ad ← Native adı, satır no verildi) ·
`slots.json` = `kit-meta/easy/slots.json` · `module_scripts.py`, `module_constants.py`, `header_triggers.py` =
`Module_system 1.171/` içindeki kit dosyaları · mod yolu kısaltması `mods/…` = `warband-opensource-mods/mods/…`.

### 5.1 Görevlerle açılan yoldaş kazanımı
- islemler: `quest.start` ← `start_quest` (ops.json:5712); `quest.complete` ← `complete_quest` (:5725); `troop.join` ← `troop_join` (:5396); `party.add_members` ← `party_add_members` (:6703); `troop.slot` ← `troop_set_slot` (:2437)
- native betik: `recruit_troop_as_companion` (module_scripts.py:25870) — kahramanı yoldaş konumuna geçirip ana partiye katar; `start_quest` (module_scripts.py:31646)
- slot: `quest.giver_troop` (module_constants.py:1079), `quest.target_troop` (:1075); yoldaş konumu için kit kolay slot adı yok
- mod ornegi: mods/14-dickplomacy-reloaded/source/companions_scripts.py:1203 (`slot_troop_occupation` == `slto_player_companion`)
- zorluk: kolay — kazanım betiği ve görev işlemleri hazır; yalnız koşul akışı yazılır.

### 5.2 Yoldaş rolleri, beceriler ve oyuncuya sağladıkları
- islemler: `troop.raise_skill` ← `troop_raise_skill` (ops.json:6202); `troop.raise_attribute` ← `troop_raise_attribute` (:6187); `troop.add_xp` ← `add_xp_to_troop` (:4778); `troop.slot` ← `troop_set_slot` (:2437)
- native betik: `initialize_npcs` (module_scripts.py:34180) — her yoldaşın kişilik, ahlak ve ücret değerlerini slotlarına yazar
- slot: `troop.slot` (serbest slot); yoldaş "rolü" için kit kolay slot adı yok
- mod ornegi: mods/14-dickplomacy-reloaded/source/companions_scripts.py:1203 (yoldaş işareti slotta tutuluyor)
- zorluk: orta — "rol" kavramı Native'de yok; beceri işlemleri hazır, slot şeması elle kurulur.

### 5.3 İlişki/loyalty ve özel beceri öğretimi
- islemler: `game.relation` ← `set_relation` (ops.json:5655); `troop.raise_skill` ← `troop_raise_skill` (:6202); `troop.add_xp` ← `add_xp_to_troop` (:4778)
- native betik: `reduce_companion_morale_for_clash` (module_scripts.py:34808) — çatışmada şikayet puanı ekler
- slot: `troop.player_relation` (module_constants.py:689), `troop.morality_state` (:766), `troop.morality_value` (:778)
- mod ornegi: mods/14-dickplomacy-reloaded/source/module_game_menus.py:18213 (`set_relation` ile ilişki yazımı)
- zorluk: kolay — ilişki/moral slotları ve işlemleri hazır; eşik kontrolü tek koşul.

### 5.4 Marnid'in kişisel istek/ekstra envanter etkileşimi
- islemler: `item.kind_count` ← `store_item_kind_count` (ops.json:12402); `troop.add_item` ← `troop_add_item` (:6285); `troop.remove_item` ← `troop_remove_item` (:6300); `troop.add_gold` ← `troop_add_gold` (:6257)
- native betik: `get_troop_item_amount` (module_scripts.py:33967) — envanterde belirli eşyadan kaç tane var
- slot: `item.slot` (ops.json:2542), `quest.target_item` (module_constants.py:1087)
- mod ornegi: mods/14-dickplomacy-reloaded/source/cstm_scripts.py:1143 (`store_item_kind_count` ile envanter sayımı)
- zorluk: kolay — sayım ve eşya değişimi hazır işlemlerle kurulur.

### 5.5 Yoldaş sağlığı ve ilişkiyi etkileyen tavern/camp ayrıntıları
- islemler: `troop.health` ← `troop_set_health` (ops.json:6532); `troop.add_xp` ← `add_xp_to_troop` (:4778); `troop.slot` ← `troop_set_slot` (:2437)
- native betik: `party_wound_all_members_aux` (module_scripts.py:20176) — kadroyu yaralar, kahraman canını sıfırlar
- slot: `troop.morality_value` (module_constants.py:778)
- mod ornegi: yok (taramada bu satıra yakın mod kanıtı çıkmadı)
- zorluk: orta — sağlık/moral hazır ama tavern-camp olaylarının yeri Native'de menü/diyalog tarafında.
- guven: dusuk — tavern/camp olayının tam yeri mod kanıtıyla doğrulanmadı; işlem eşlemesi sağlam.

### 5.6 Bağımsız/otonom yoldaş partisi, geri dönüş ve iaşe
- islemler: `party.spawn_around` ← `spawn_around_party` (ops.json:4948); `party.faction` ← `party_set_faction` (:6847); `party.slot` ← `party_set_slot` (:2452); `call.script` ← `call_script` (:10)
- native betik: `party_add_party` (module_scripts.py:15523), `party_add_party_companions` (:15441) — kahraman taşıma `$g_move_heroes` ile
- slot: `party.slot` (ops.json:2452), `party.leader_last_courted` (module_constants.py:314)
- mod ornegi: mods/14-dickplomacy-reloaded/source/freelancer_game_menus.py:162 (`spawn_around_party`)
- zorluk: orta — parti doğurma/katma hazır; "geri dönüş" zamanlaması tetik yazımı ister.

### 5.7 Savaş ekibi ve yoldaşların taktik rolü
- islemler: `agent.team` ← `agent_set_team` (ops.json:8786); `party.slot` ← `party_set_slot` (:2452); `party.ai_object` ← `party_set_ai_object` (:7064)
- native betik: `party_calculate_strength` (module_scripts.py:14972) — birliğin toplam gücü
- slot: `troop.slot` (ops.json:2437)
- mod ornegi: mods/14-dickplomacy-reloaded/source/module_game_menus.py:4583-4584 (`party_set_ai_behavior` + `party_set_ai_object` ile parti yönlendirme)
- zorluk: zor — taktik davranış Native'de yapay zekâya gömülü; UW'de eşdeğer karar mekanizması yok.

### 5.8 İyilik/kötülük seçiminde yoldaşların ayrılması ve hikâyeye dönüşmesi
- islemler: `party.remove_members` ← `party_remove_members` (ops.json:6778); `troop.slot` ← `troop_set_slot` (:2437); `quest.slot` ← `quest_set_slot` (:2527)
- native betik: `retire_companion` (module_scripts.py:34788), `party_remove_all_companions` (:15342)
- slot: `troop.player_relation` (module_constants.py:689)
- mod ornegi: mods/14-dickplomacy-reloaded/source/companions_scripts.py:1203 (yoldaş işaretinin slot üzerinden yönetimi)
- zorluk: kolay — ayrılma betikleri hazır; seçim dalı quest slotlarıyla yazılır.

### 5.9 Parti kapasitesi, ekipman ve yan birlik ilerlemesi
- islemler: `party.size` ← `store_party_size` (ops.json:12318); `party.num_companions` (:6575); `troop.inventory_slot` ← `troop_set_inventory_slot` (:6474); `troop.add_xp` ← `add_xp_to_troop` (:4778)
- native betik: `game_get_party_companion_limit` (module_scripts.py:4490) — limit 30 + 5×liderlik + karizma + şöhret/25
- slot: `party.slot` (ops.json:2452), `troop.inventory_slot` (:6474)
- mod ornegi: mods/14-dickplomacy-reloaded/source/c3_game_menus.py:96-106 (`troop_add_gold` + `troop_add_item` ile teçhizat)
- zorluk: orta — kapasite formülü motora bağlı; ekipman kısmı hazır.

### 6.1 Ekipman kristalle birleştirme ve geri ayırma (v1.040)
- islemler: `troop.inventory_slot_modifier` ← `troop_set_inventory_slot_modifier` (ops.json:6489) / `troop_get_inventory_slot_modifier` (:6459); `troop.inventory_slot` ← `troop_set_inventory_slot` (:6474); `item.kind_count` (:12402); `troop.remove_item` (:6300)
- native betik: `initialize_item_info` (module_scripts.py:6194) — eşya temel değerleri (modifier tablosu değil)
- slot: `item.slot` ← `item_set_slot` (ops.json:2542)
- mod ornegi: mods/14-dickplomacy-reloaded/source/companions_scripts.py:661 (`troop_set_inventory_slot_modifier` ile eşya değiştirme)
- zorluk: orta — birleştirme/geri alma durumu elle tutulur; işlemler hazır.

### 6.2 Rastgele özel silahlar ve istatistik etkileri
- islemler: `item.type` ← `item_get_type` (ops.json:6561); `item.slot` (:2542); `troop.add_item` ← `troop_add_item` (:6285, modifier parametresi alır); `troop.inventory_slot_modifier` (:6489)
- native betik: `initialize_item_info` (module_scripts.py:6194)
- slot: `item.slot` (ops.json:2542)
- mod ornegi: mods/14-dickplomacy-reloaded/source/companions_scripts.py:1366 (rastgele ganimet modifier'ı slotlara yazılıyor)
- zorluk: orta — rastgele seçim kolay; istatistik etkisi modifier numaralarına bağlı.

### 6.3 Kristal/özel ganimet ve düşüş koşulu
- islemler: `item.kind_count` ← `store_item_kind_count` (ops.json:12402); `troop.add_item` (:6285); `party.add_prisoners` ← `party_add_prisoners` (:6718)
- native betik: `event_player_defeated_enemy_party` (module_scripts.py:34648) — düşman parti yenilince sayaç/savaş tetiği
- slot: `item.slot` (ops.json:2542)
- mod ornegi: mods/14-dickplomacy-reloaded/source/cstm_scripts.py:1143
- zorluk: orta — düşüş olasılığı savaş sonrası tetike bağlanmalı; eşya verme hazır.

### 6.4 Zendar erken görev ekipmanı: 25 göçebe zırhı ve Fire Spar
- islemler: `item.kind_count` ← `store_item_kind_count` (ops.json:12402); `troop.add_item` (:6285); `troop.remove_item` (:6300); `troop.add_gold` (:6257)
- native betik: `get_troop_item_amount` (module_scripts.py:33967)
- slot: `quest.target_item` (module_constants.py:1087)
- mod ornegi: mods/14-dickplomacy-reloaded/source/c3_game_menus.py:96-106 (`troop_add_gold` + `troop_add_item` ile ödül)
- zorluk: kolay — S1 ölçüm setinde M2 olarak zaten eşlendi; sayım eşiği + ödül yeter.

### 6.5 Artefakt ve benzersiz silahların görevle edinimi
- islemler: `quest.start` ← `start_quest` (ops.json:5712); `quest.slot` ← `quest_set_slot` (:2527); `troop.add_item` (:6285)
- native betik: `start_quest` (module_scripts.py:31646), `report_quest_troop_positions` (:31733)
- slot: `quest.target_item` (module_constants.py:1087), `quest.importance` (:1094)
- mod ornegi: mods/14-dickplomacy-reloaded/source/freelancer_scripts.py:117-119 (`quest_set_slot` ile önem/xp/altın)
- zorluk: kolay — görev ve eşya işlemleri hazır.

### 6.6 Artefakt kristalleri: yetenek, beceri ve stratejik bonuslar
- islemler: `troop.raise_skill` ← `troop_raise_skill` (ops.json:6202); `troop.raise_attribute` (:6187); `item.slot` (:2542); `troop.inventory_slot_modifier` (:6489)
- native betik: `initialize_item_info` (module_scripts.py:6194)
- slot: `item.slot` (ops.json:2542)
- mod ornegi: mods/14-dickplomacy-reloaded/source/companions_scripts.py:661
- zorluk: orta — "stratejik bonus" (parti geneline etki) tek işlemde yok; her etki ayrı yazılır.

### 6.7 Özel mücevherler: Ward of Earth, Guidance of Sky ve Sea's Grace
- islemler: `item.slot` ← `item_set_slot` (ops.json:2542); `item.kind_count` (:12402); `troop.inventory_slot_modifier` (:6489)
- native betik: `get_troop_item_amount` (module_scripts.py:33967)
- slot: `item.slot` (ops.json:2542)
- mod ornegi: mods/14-dickplomacy-reloaded/source/cstm_scripts.py:1143
- zorluk: orta — mücevher türü kit'te ayrı değil (`item.type` ile ayrılır); üç etki elle yazılır.

### 6.8 Zindan ganimeti, zırh ve dungeon tekrarı
- islemler: `item.kind_count` (ops.json:12402); `troop.add_item` (:6285); `prop.slot` ← `scene_prop_set_slot` (:2587)
- native betik: `replace_scene_items_with_spawn_items_before_ms` (module_scripts.py:46382), `..._after_ms` (:46404) — sahne eşyalarını gizleyip geri koyar
- slot: `prop.slot` (ops.json:2587); sahne prop'ları için kit kolay slot adı yok
- mod ornegi: mods/17-nmc-enhanced-module-system/module_mission_templates.py:1468 (`scene_prop_set_slot` görev içinde)
- zorluk: orta — "alındı" durumu prop slotunda tutulur; eşya işlemleri hazır.

### 6.9 Turnuva, Damascus zırh takımı ve son oyun ödülleri
- islemler: `troop.add_item` (ops.json:6285); `item.kind_count` (:12402); `troop.add_gold` (:6257)
- native betik: `set_items_for_tournament` (module_scripts.py:38789) — 32 yarışmacıya silah/zırh seçer; `fill_tournament_participants_troop` (:35148)
- slot: `item.slot` (ops.json:2542)
- mod ornegi: mods/14-dickplomacy-reloaded/source/c3_game_menus.py:96-106
- zorluk: orta — turnuva akışı Native görev şablonunda (`mt_arena_melee_fight`, bakınız module_scripts.py:38789 açıklaması); ödül kısmı kolay.

### 6.10 Özel kalkan ve at zırhı/at ekipmanı
- islemler: `troop.inventory_slot_modifier` (ops.json:6489); `troop.add_item` (:6285, modifier); `item.type` (:6561)
- native betik: `shield_item_set_banner` (module_scripts.py:32940) — kalkan yüzeyine sancak görseli atar
- slot: `item.slot` (ops.json:2542)
- mod ornegi: mods/14-dickplomacy-reloaded/source/companions_scripts.py:661
- zorluk: zor — kalkan sancağı motor görsel işi; at zırhı ayrı eşya kaydı ister.
- guven: dusuk — rapor satırının kendi güveni "Düşük-orta"; at ekipmanı için kit kanıtı ayrıca doğrulanmadı.

### 7.1 Özel ve sıkıştırılmış kampanya haritası
- islemler: `party.icon` ← `party_set_icon` (ops.json:7522); `party.slot` ← `party_set_slot` (:2452); `scene.slot` ← `scene_set_slot` (:2482)
- native betik: yok (harita içeriği modül verisi; bu iş için kit betiği bulunamadı)
- slot: `scene.slot` (ops.json:2482)
- mod ornegi: yok
- zorluk: zor — harita modül verisi; işlem eşlemesi yalnız simge/slot düzeyinde kalıyor.
- guven: dusuk — harita dosyası/modül verisi tarafı bu taramada doğrulanmadı.

### 7.2 Beş krallık, tanıdık fraksiyonlar ve karanlık fraksiyonun yükselişi
- islemler: `faction.slot` ← `faction_set_slot` (ops.json:2467); `game.relation` ← `set_relation` (:5655); `faction.name` ← `faction_set_name` (:5670); `faction.color` ← `faction_set_color` (:5684)
- native betik: `faction_recalculate_strength` (module_scripts.py:17068)
- slot: `faction.leader` (module_constants.py:105)
- mod ornegi: mods/14-dickplomacy-reloaded/source/module_game_menus.py:18213 (`set_relation`)
- zorluk: kolay — faction kayıtları ve ilişki işlemleri hazır.

### 7.3 Kampanya omurgası: ana görevler, av hedefleri ve ilerleme kapıları
- islemler: `quest.start` ← `start_quest` (ops.json:5712); `quest.slot` ← `quest_set_slot` (:2527); `quest.complete` (:5725); `quest.fail` (:5751)
- native betik: `start_quest` (module_scripts.py:31646), `fail_quest` (:31721)
- slot: `quest.target_troop` (module_constants.py:1075), `quest.target_center` (:1074), `quest.importance` (:1094)
- mod ornegi: mods/14-dickplomacy-reloaded/source/freelancer_scripts.py:117-119
- zorluk: kolay — görev durum makinesi hazır işlemlerle yazılır.

### 7.4 İyi/kötü rota ve Zendar kuşatmasının kampanya dönüm noktası olması
- islemler: `quest.slot` (ops.json:2527); `faction.slot` (:2467); `game.relation` (:5655); `party.faction` ← `party_set_faction` (:6847)
- native betik: `event_kingdom_make_peace_with_kingdom` (module_scripts.py:25306)
- slot: `quest.current_state` (module_constants.py:1084)
- mod ornegi: mods/14-dickplomacy-reloaded/source/freelancer_scripts.py:117-119
- zorluk: orta — iki rota kalıcı durum ister (quest/faction slotları); kuşatma kararı Native'e bağlı.

### 7.5 Lordlar, kral ve krallık savaşlarıyla hikâye etkileşimi
- islemler: `faction.slot` (ops.json:2467); `party.faction` ← `party_set_faction` (:6847); `game.relation` ← `set_relation` (:5655); `store_faction_of_party` (:12642); `call.script` ← `call_script` (:10)
- native betik: `event_kingdom_make_peace_with_kingdom` (module_scripts.py:25306), `faction_recalculate_strength` (:17068)
- slot: `faction.leader` (module_constants.py:105)
- mod ornegi: mods/14-dickplomacy-reloaded/source/module_game_menus.py:18213
- zorluk: orta — diplomasi Native betiklerine bağlı; UW'de karşılığı yok (S1 ölçüm setinde M5).

### 7.6 Savaş, esir lord ve teslimiyet diyaloglarının koşulları
- islemler: `party.add_prisoners` ← `party_add_prisoners` (ops.json:6718); `mission.start_conversation` ← `start_mission_conversation` (:10206); `game.relation` (:5655)
- native betik: `event_hero_taken_prisoner_by_player` (module_scripts.py:34912), `exchange_prisoners_between_factions` (:25687)
- slot: `troop.player_relation` (module_constants.py:689)
- mod ornegi: yok (bu satır için uygun mod kanıtı çıkmadı)
- zorluk: orta — esir taşıma hazır; teslimiyet koşulları diyalog/menü tarafında kurulur.
- guven: dusuk — teslimiyet diyalog koşulunun tam yeri mod kanıtıyla doğrulanmadı.

### 7.7 Şehir, kale ve köylerin hikâye kullanım biçimleri
- islemler: `scene.jump` ← `jump_to_scene` (ops.json:10166); `screen.mission` ← `change_screen_mission` (:11260); `party.slot` ← `party_set_slot` (:2452)
- native betik: `give_center_to_faction` (module_scripts.py:20371)
- slot: `scene.slot` (ops.json:2482)
- mod ornegi: mods/14-dickplomacy-reloaded/source/module_game_menus.py:6546 (`set_jump_mission` + `jump_to_scene` + `change_screen_mission` ile şehir kapısı)
- zorluk: kolay — menü + sahne geçişi hazır.

### 7.8 Dolaşan düşman orduları ve kampanya AI'sine yönelik müdahaleler
- islemler: `party.spawn_around` ← `spawn_around_party` (ops.json:4948); `party.ai_object` ← `party_set_ai_object` (:7064); `call.script` (:10)
- native betik: `party_set_ai_state` (module_scripts.py:22748) — partiye yapay zekâ durumu ve hedef verir
- slot: `party.slot` (ops.json:2452)
- mod ornegi: mods/14-dickplomacy-reloaded/source/module_simple_triggers.py:872-873 (`party_set_ai_behavior` + `party_set_ai_object`)
- zorluk: orta — yapay zekâ durumu Native betiğine bağlı; UW'de doğrudan karşılığı yok.

### 7.9 Partiden ayrı NPC birlikleri, yerleşimlere dönüş ve kralın ordusu
- islemler: `party.spawn_around` (ops.json:4948); `party.faction` (:6847); `party.slot` (:2452); `call.script` (:10)
- native betik: `party_add_party` (module_scripts.py:15523), `party_add_party_companions` (:15441)
- slot: `party.leader_last_courted` (module_constants.py:314)
- mod ornegi: mods/14-dickplomacy-reloaded/source/freelancer_game_menus.py:162 (`spawn_around_party`)
- zorluk: orta — parti doğurma/katma hazır; dönüş koşulu elle yazılır.

### 7.10 Kendi krallığını kurma ve Native diplomasi beklentilerindeki belirsizlik
- islemler: `faction.slot` (ops.json:2467); `game.relation` (:5655); `party.faction` (:6847)
- native betik: `event_kingdom_make_peace_with_kingdom` (module_scripts.py:25306)
- slot: `faction.leader` (module_constants.py:105)
- mod ornegi: mods/14-dickplomacy-reloaded/source/module_game_menus.py:18213
- zorluk: zor — "yeni krallık açma" tek bir kit işlemi olarak bulunamadı; akış betiklere gömülü.
- guven: dusuk — krallık kurma için doğrulanabilir tek işlem yok; satır "belirsizlik" olarak duruyor.

### 7.11 Sürüm uyumluluğu ve sürüm ayrımı
- kapsam dışı: mekanik değil, kapsam/sürüm notu (docs/meclis/v2/STRES_LND.md:19-20).
- islemler: yok
- native betik: yok
- slot: yok
- mod ornegi: yok
- zorluk: — (mekanik değil; işlem eşlemesi yapılmadı)
- guven: dusuk — mekanik olmadığı için kit eşlemesi bilinçli olarak yapılmadı.

### 8.1 Açılışta Zendar tavernası ve kâbus anlatısı
- islemler: `mission.jump` ← `set_jump_mission` (ops.json:10180); `scene.jump` ← `jump_to_scene` (:10166); `screen.mission` ← `change_screen_mission` (:11260); `mission.cam_set_mode` ← `mission_cam_set_mode` (:10864); `mission.cam_animate_to_position` (:10986); `mission.start_conversation` (:10206)
- native betik: `setup_troop_meeting` (module_scripts.py:15256) — sahneyi hazırlayıp konuşmayı açar
- slot: yok (sinematik için kit kolay slot adı yok)
- mod ornegi: mods/14-dickplomacy-reloaded/source/module_game_menus.py:6548 (Zendar tavernasına `jump_to_scene` + `change_screen_mission`)
- motor siniri adayi: `ti_before_mission_start` yalnız görev şablonlarında kullanılabilir (header_triggers.py:18) — sinematik zamanlaması oradan bağlanır
- zorluk: kolay — hazır kamera ve sahne işlemleri var (S1 ölçüm setinde M9).

### 8.2 Görev işaretli köyde gizli hazine mağarası ve ilk mücevher
- islemler: `prop.slot` ← `scene_prop_set_slot` (ops.json:2587); `scene.jump` ← `jump_to_scene` (:10166); `item.kind_count` ← `store_item_kind_count` (:12402); `troop.add_item` ← `troop_add_item` (:6285)
- native betik: `replace_scene_items_with_spawn_items_before_ms` (module_scripts.py:46382) — sahne eşyalarını gizleyip sonra geri koyar
- slot: `prop.slot` (ops.json:2587); kit kolay slot listesinde scene_prop slot adı yok
- mod ornegi: mods/17-nmc-enhanced-module-system/module_mission_templates.py:1468
- motor siniri adayi: `ti_on_scene_prop_use` yalnız module_scene_props tetiklerinde (header_triggers.py:53)
- zorluk: orta — hazine "açıldı" bilgisi prop slotunda tutulur; eşya verme hazır.

### 8.3 Kayıp Şövalye ve göl sahnesinden ayrı dungeon girişine ulaşma
- islemler: `scene.jump` ← `jump_to_scene` (ops.json:10166); `screen.mission` ← `change_screen_mission` (:11260); `mission.jump` ← `set_jump_mission` (:10180); `mission.finish` ← `finish_mission` (:10153)
- native betik: `setup_troop_meeting` (module_scripts.py:15256)
- slot: yok (sahne zinciri için kit kolay slot adı yok)
- mod ornegi: mods/14-dickplomacy-reloaded/source/module_game_menus.py:6546
- zorluk: kolay — sahne zinciri hazır geçiş işlemleriyle kurulur.

### 8.4 Beş ipucu ve Mirror of Truth ile gizli Secret Scroll bulmacası
- islemler: `quest.slot` ← `quest_set_slot` (ops.json:2527); `prop.slot` ← `scene_prop_set_slot` (:2587); `item.kind_count` (:12402)
- native betik: `report_quest_troop_positions` (module_scripts.py:31733) — görev notu/konum güncellemesi
- slot: `quest.object_state` (module_constants.py:1091), `quest.target_state` (:1090)
- mod ornegi: mods/17-nmc-enhanced-module-system/module_mission_templates.py:1468 (prop slotunda durum tutma)
- zorluk: orta — beş ipucu bayrak olarak quest slotunda elle tutulur.

### 8.5 Zendar köprüsünde kalkanla tetiklenen gizli karşılaşma
- islemler: `prop.slot` ← `scene_prop_set_slot` (ops.json:2587); `mission.start_conversation` ← `start_mission_conversation` (:10206); `item.kind_count` (:12402) (kalkan envanterde mi)
- native betik: `get_troop_item_amount` (module_scripts.py:33967) — kalkan sayımı; `shield_item_set_banner` (:32940)
- slot: `prop.slot` (ops.json:2587); scene_prop slot adı kit kolay listesinde yok
- mod ornegi: mods/17-nmc-enhanced-module-system/module_mission_templates.py:1468
- motor siniri adayi: `ti_on_scene_prop_hit` yalnız module_scene_props tetiklerinde (header_triggers.py:44)
- zorluk: zor — tetik prop tarafında; karşılaşma koşulu elle bağlanır.
- guven: dusuk — kalkan vuruşuyla tetiklenme motor tarafında; oyun içi doğrulama gerek.

### 8.6 Sahne içi konuşmalar ve görev akışının dallanması
- islemler: `mission.start_conversation` ← `start_mission_conversation` (ops.json:10206); `quest.start` ← `start_quest` (:5712); `quest.slot` ← `quest_set_slot` (:2527)
- native betik: `setup_troop_meeting` (module_scripts.py:15256) — sahneyi kurup konuşmayı açar
- slot: `quest.giver_troop` (module_constants.py:1079)
- mod ornegi: mods/14-dickplomacy-reloaded/source/companions_game_menus.py:63 (`jump_to_scene` ile konuşma sahnesi)
- zorluk: kolay — konuşma işlemi ve görev slotları hazır.

### 8.7 Zendar kuşatma savunması: hikâye tetiklemeli görev sahnesi
- islemler: `party.slot` ← `party_set_slot` (ops.json:2452); `scene.slot` ← `scene_set_slot` (:2482); `mission.jump` ← `set_jump_mission` (:10180); `screen.mission` ← `change_screen_mission` (:11260)
- native betik: `party_calculate_strength` (module_scripts.py:14972), `game_event_simulate_battle` (:3081)
- slot: `party.slot` (ops.json:2452)
- mod ornegi: mods/14-dickplomacy-reloaded/source/module_simple_triggers.py:872-873
- zorluk: orta — kuşatma menüleri Native'e bağlı; sahne kurulumu hazır.

### 8.8 Özel hazineler ve chest/prop tekrar kullanımı
- islemler: `prop.slot` ← `scene_prop_set_slot` (ops.json:2587); `item.kind_count` ← `store_item_kind_count` (:12402); `troop.add_item` ← `troop_add_item` (:6285)
- native betik: `replace_scene_items_with_spawn_items_before_ms` (module_scripts.py:46382), `..._after_ms` (:46404)
- slot: `prop.slot` (ops.json:2587)
- mod ornegi: mods/17-nmc-enhanced-module-system/module_mission_templates.py:1468
- zorluk: orta — "açıldı" bilgisi prop slotunda; görev sonrası sıfırlama elle yazılır.

Kapsam: yukarıdaki 38 satırın (5.1-5.9, 6.1-6.10, 7.1-7.11, 8.1-8.8) tamamı işlendi; eksik ad yok.
Düşük güvenli satırlar: 5.5, 6.10, 7.1, 7.6, 7.10, 7.11, 8.5 (her biri kendi notuyla).
