# S1 - bolum 1-4: mekanik envanterinin yapısal anlamı

Kaynak satırlar: `docs/meclis/v2/STRES_LND.md:54-62` (1.1-1.9), `:68-88` (2.1-2.21), `:94-97` (3.1-3.4),
`:103-111` (4.1-4.9). İşlem/slot adları `kit-meta/easy/ops.json` ve `kit-meta/easy/slots.json` üzerinden,
native betik satırları `kit-meta/aciklama/scripts.json` ve `mission_templates.json` üzerinden doğrulandı.
Kanıtlanamayan ayrıntılar `guven: dusuk` ile işaretlidir; hiçbir ad tahmin edilmedi.

### 1.1 Sürüm kimliği ve hikâye kapsamı
- islemler: yok - bu satır mekanik değil, kapsam/sürüm notu (`docs/meclis/v2/STRES_LND.md:19`)
- native betik: yok
- slot: yok
- mod ornegi: yok
- zorluk: kolay - veri gerektirmeyen kapsam notu
- guven: dusuk - mekanik olmadığı için op/betik kanıtı yok

### 1.2 Başlangıç, Zendar ve Nehir Korsanları görevi
- islemler: quest.start <- start_quest (kit-meta/easy/ops.json:5712), quest.active <- check_quest_active (:784), quest.complete <- complete_quest (:5725)
- native betik: script_start_quest (module_scripts.py:31646), script_end_quest (module_scripts.py:31747)
- slot: quest.giver_troop (kit-meta/easy/slots.json:2641), quest.current_state (:2593)
- mod ornegi: warband-opensource-mods/mods/09-between-empires/SourceCode/module_dialogs.py:2252 (diyalogdan script_start_quest)
- zorluk: kolay - hazır görev işlemleriyle düz zincir

### 1.3 Dark Pilgrims, Dark Hunters ve Dark Knights avı
- islemler: quest.start <- start_quest (ops.json:5712), quest.slot <- quest_set_slot (:2527), quest.fail <- fail_quest (:5751)
- native betik: script_start_quest (module_scripts.py:31646), script_abort_quest (module_scripts.py:27252)
- slot: quest.target_troop (slots.json:2761), quest.target_party (:2737)
- mod ornegi: 09-between-empires/SourceCode/module_dialogs.py:3237 (görev başlatıp quest_set_slot ile hedef yazma)
- zorluk: orta - düşman partisi doğurma ve hedef takibi ayrı betik işi

### 1.4 Beş ipucu, Star Horn, gem'ler ve Mirror of Truth
- islemler: item.slot <- item_set_slot (ops.json:2542), quest.slot <- quest_set_slot (:2527), quest.setup_text <- setup_quest_text (:5804)
- native betik: script_start_quest (module_scripts.py:31646)
- slot: quest.temp_slot (slots.json:2769), quest.object_state (:2681)
- mod ornegi: 09-between-empires/SourceCode/module_dialogs.py:3238 (görev slotuna durum yazma)
- zorluk: zor - beş ayrı ipucu durumunu aynı görevde tutmak gerekiyor
- guven: dusuk - "gem/Mirror" eşya kimlikleri kit envanterinde doğrulanmadı

### 1.5 Ulusal turnuva, Rolf'un kurtarışı ve deniz yolculuğu
- islemler: quest.slot <- quest_set_slot (ops.json:2527), party.add_members <- party_add_members (docs/meclis/v2/STRES_LND.md:33)
- native betik: script_set_items_for_tournament (module_scripts.py:38789), script_end_tournament_fight (module_scripts.py:35391)
- slot: agent.tournament_point (slots.json:195), quest.giver_center (:2633)
- mod ornegi: warband-opensource-mods/mods/17-nmc-enhanced-module-system/tournament_scripts.py:503
- zorluk: orta - turnuva hazır, kurtarma ve deniz geçişi menü/betik işi

### 1.6 Light/Darkness seçimi ve koşullu diyalog rotası
- islemler: quest.start <- start_quest (ops.json:5712), quest.slot <- quest_set_slot (:2527), quest.active <- check_quest_active (:784) (ayrıca `docs/meclis/v2/STRES_LND.md:31`)
- native betik: script_start_quest (module_scripts.py:31646), script_conclude_quest (module_scripts.py:31697)
- slot: quest.object_state (slots.json:2681), quest.temp_slot (:2769)
- mod ornegi: 09-between-empires/SourceCode/module_dialogs.py:3237-3241 (call_script + quest_set_slot)
- zorluk: orta - seçim kalıcı bir görev slotu olarak tutulmalı

### 1.7 Light rotası ve Chapter I finali: Zendar kuşatması
- islemler: quest.succeed <- succeed_quest (ops.json:5738), mission.jump <- set_jump_mission (docs/meclis/v2/STRES_LND.md:36)
- native betik: script_prepare_town_to_fight (module_scripts.py:47882), script_cf_siege_move_belfry (module_scripts.py:29633)
- slot: slot_center_is_besieged_by (slots.json:460)
- mod ornegi: yok - modlarda özel Zendar kuşatması bulunamadı
- zorluk: zor - kuşatma şablonları ve belfry/merdiven akışı birlikte kurulmalı

### 1.8 Darkness rotası sonrası durum ve sonun belirsizliği
- islemler: game.quest_progression <- set_quest_progression (ops.json:5777), quest.conclude <- conclude_quest (:5791)
- native betik: script_conclude_quest (module_scripts.py:31697)
- slot: quest.current_state (slots.json:2593)
- mod ornegi: 09-between-empires/SourceCode/module_dialogs.py:3238
- zorluk: kolay - yalnız durum bayrağı ve metin
- guven: dusuk - raporun kendisi "belirsiz son" diyor, kesin durum makinesi tanımlı değil

### 1.9 Gizli scroll bulmacası ve küçük arayüz/etkileşim ayrıntıları
- islemler: item.slot <- item_set_slot (ops.json:2542), troop.raise_skill <- troop_raise_skill (docs/meclis/v2/STRES_LND.md:37), presentation.start <- start_presentation (aynı satır)
- native betik: script_start_quest (module_scripts.py:31646)
- slot: quest.temp_slot (slots.json:2769)
- mod ornegi: yok - bulmacaya özel mod kanıtı bulunamadı
- zorluk: orta - sunum + eşya slotu yeterli
- guven: dusuk - bulmacanın kuralı (hangi eşya/sekans) kaynakta yok

### 2.1 Yan görev zincirlerinin konuşma/ana görev aşamalarına bağlı olması ve diyalogdan çıkmama uyarısı
- islemler: quest.active <- check_quest_active (ops.json:784), quest.slot <- quest_set_slot (:2527)
- native betik: script_start_quest (module_scripts.py:31646)
- slot: quest.current_state (slots.json:2593), quest.giver_troop (:2641)
- mod ornegi: 09-between-empires/SourceCode/module_dialogs.py:2252
- zorluk: orta - koşul ifadeleri diyalog menülerine yazılır

### 2.2 Eğitmen Guy: hikâye, eğitim, öznitelik seçimi ve dördüncü ipucu
- islemler: troop.raise_attribute <- troop_raise_attribute (ops.json:6187), troop.add_xp <- add_xp_to_troop (`docs/meclis/v2/STRES_LND.md:37`)
- native betik: script_start_training_at_training_ground (module_scripts.py:16575)
- slot: quest.temp_slot (slots.json:2769)
- mod ornegi: 09-between-empires/SourceCode/ID_mission_templates.py:21 (mt_training_ground_training)
- zorluk: orta - antrenman şablonu hazır, ipucu dallanması elle yazılır

### 2.3 Robin the Fat: Fire Spar arayışı ve silah ödülü
- islemler: quest.succeed <- succeed_quest (ops.json:5738), troop.add_item <- troop_add_item (:6285)
- native betik: script_start_quest (module_scripts.py:31646), script_end_quest (module_scripts.py:31747)
- slot: quest.temp_slot (slots.json:2769)
- mod ornegi: 09-between-empires/SourceCode/module_dialogs.py:20687 (envanter sayımıyla görev kontrolü)
- zorluk: orta - ödül eşyası adı kit envanterinden seçilmeli

### 2.4 Zırhçı Alix: 25 Nomad Armor toplama
- islemler: item.kind_count <- store_item_kind_count (ops.json:12402), troop.remove_item <- troop_remove_item (:6300) (ayrıca `docs/meclis/v2/STRES_LND.md:32`)
- native betik: script_start_quest (module_scripts.py:31646)
- slot: quest.target_amount (slots.json:2697), quest.target_item (:2729)
- mod ornegi: 09-between-empires/SourceCode/module_dialogs.py:20687
- zorluk: kolay - sayım eşiği + eşya silme

### 2.5 Kelavis'in Zendar yakınındaki haydut sığınağı görevi
- islemler: quest.start <- start_quest (ops.json:5712), quest.slot <- quest_set_slot (:2527)
- native betik: script_enter_dungeon (module_scripts.py:25946)
- slot: quest.target_party (slots.json:2737), quest.temp_slot (:2769)
- mod ornegi: 09-between-empires/SourceCode/module_dialogs.py:2252
- zorluk: orta - sığınak sahnesi + tek seferlik görev durumu
- guven: dusuk - sığınağın hangi şablonla açıldığı kaynakta doğrulanamadı

### 2.6 Suker'in Dranton borcunu tahsil etme görevi
- islemler: quest.slot <- quest_set_slot (ops.json:2527), troop.add_gold <- troop_add_gold (docs/meclis/v2/STRES_LND.md:32)
- native betik: script_start_quest (module_scripts.py:31646)
- slot: quest.gold_reward (slots.json:2649)
- mod ornegi: 09-between-empires/SourceCode/module_dialogs.py:3238
- zorluk: kolay - para/ödül muhasebesi

### 2.7 Shoey'nin 9-6-2 bilmecesi
- islemler: quest.temp_slot <- quest_set_slot (ops.json:2527) ile cevap saklama, game.key_clicked <- game_key_clicked (:461)
- native betik: yok - bilmeceye özel Native betiği bulunamadı
- slot: quest.temp_slot (slots.json:2769)
- mod ornegi: yok
- zorluk: orta - küçük bir sunum/menü girdisi gerekiyor
- guven: dusuk - "9-6-2" kuralının kaynak karşılığı yok

### 2.8 Shoey'nin kayıp 12 portresi ve Zendar gizli sandığı
- islemler: item.kind_count <- store_item_kind_count (ops.json:12402), troop.add_item <- troop_add_item (:6285)
- native betik: script_start_quest (module_scripts.py:31646)
- slot: quest.target_amount (slots.json:2697)
- mod ornegi: 09-between-empires/SourceCode/module_game_menus.py:15134 (menüde eşya sayımı)
- zorluk: orta - 12 ayrı eşya kontrolü ve sandık menüsü

### 2.9 Beş ipucu, Mirror of Truth ve Derchios kalesindeki gizli parşömen
- islemler: item.slot <- item_set_slot (ops.json:2542), quest.slot <- quest_set_slot (:2527)
- native betik: script_enter_dungeon (module_scripts.py:25946), script_start_quest (module_scripts.py:31646)
- slot: quest.temp_slot (slots.json:2769), quest.object_state (:2681)
- mod ornegi: 09-between-empires/SourceCode/module_dialogs.py:3238
- zorluk: orta - ipucu sayacı + kilitli parşömen

### 2.10 Horse Market: Black Khergit avı, at yarışları ve ikinci ipucu
- islemler: agent.speed_limit <- agent_set_speed_limit (ops.json:8291), quest.slot <- quest_set_slot (:2527)
- native betik: yok - Native'de at yarışı betiği bulunamadı
- slot: quest.target_party (slots.json:2737)
- mod ornegi: 09-between-empires/SourceCode/module_game_menus.py:11630 (at pisti sahnesini menüden seçme)
- zorluk: zor - yarış için tur/zaman ölçümü elle kurulur
- guven: dusuk - yarışın Native karşılığı (hazır betik) yok

### 2.11 Tavernede içki ısmarlamayla açılan yıldız borusu/ilk mücevher mağara kolu
- islemler: quest.start <- start_quest (ops.json:5712), item.slot <- item_set_slot (:2542)
- native betik: script_enter_dungeon (module_scripts.py:25946)
- slot: quest.temp_slot (slots.json:2769)
- mod ornegi: 09-between-empires/SourceCode/module_dialogs.py:2252
- zorluk: orta - diyalog koşulu + mağara sahnesi

### 2.12 Star Horn ipucuyla gece kampında ikinci mücevher arama
- islemler: mission.jump <- set_jump_mission (docs/meclis/v2/STRES_LND.md:36), quest.slot <- quest_set_slot (ops.json:2527)
- native betik: script_enter_dungeon (module_scripts.py:25946)
- slot: quest.temp_slot (slots.json:2769)
- mod ornegi: 09-between-empires/SourceCode/module_dialogs.py:3238
- zorluk: orta - kamp menüsünden sahneye geçiş

### 2.13 Demir kalkan, nehir tanrıçası ve Shield of Fate
- islemler: item.slot <- item_set_slot (ops.json:2542), troop.add_item <- troop_add_item (:6285)
- native betik: yok - göreve özel Native betiği bulunamadı
- slot: quest.temp_slot (slots.json:2769)
- mod ornegi: yok
- zorluk: orta - eşya durumu + diyalog
- guven: dusuk - eşya kimlikleri doğrulanmadı

### 2.14 Kayıp şövalye üzerinden isteğe bağlı zindan ve sandık keşfi
- islemler: mission.jump <- set_jump_mission (docs/meclis/v2/STRES_LND.md:36), troop.add_item <- troop_add_item (ops.json:6285)
- native betik: script_enter_dungeon (module_scripts.py:25946)
- slot: quest.temp_slot (slots.json:2769)
- mod ornegi: 09-between-empires/SourceCode/module_dialogs.py:2252
- zorluk: orta - isteğe bağlı görev bayrağı + zindan
- guven: dusuk - şövalye/zindan eşleşmesi kaynakta doğrulanmadı

### 2.15 Deniz aşırı ada, korsan sığınağı ve Mirror of Truth
- islemler: mission.jump <- set_jump_mission (docs/meclis/v2/STRES_LND.md:36), quest.succeed <- succeed_quest (ops.json:5738)
- native betik: script_enter_dungeon (module_scripts.py:25946)
- slot: quest.target_center (slots.json:2705)
- mod ornegi: 09-between-empires/SourceCode/module_dialogs.py:2252
- zorluk: zor - deniz geçişi ve ada sahnesi elle kurulur
- guven: dusuk - harita üzerinde ada/deniz yolculuğu işlemi kit listesinde bulunamadı

### 2.16 Köy elder'ından Calradia Ansiklopedisi ciltleri
- islemler: troop.add_item <- troop_add_item (ops.json:6285), item.kind_count <- store_item_kind_count (:12402)
- native betik: script_start_quest (module_scripts.py:31646)
- slot: quest.target_amount (slots.json:2697)
- mod ornegi: 09-between-empires/SourceCode/module_dialogs.py:20687
- zorluk: kolay - cilt sayımı ve ödül

### 2.17 Marnid'e pack horse verme: kamp envanter sandığı
- islemler: troop.add_item <- troop_add_item (ops.json:6285), troop.remove_item <- troop_remove_item (:6300)
- native betik: yok - kampa özel Native betiği bulunamadı
- slot: yok - envanter eşyası yeterli
- mod ornegi: 09-between-empires/SourceCode/module_game_menus.py:15134 (menüde eşya sayımı)
- zorluk: orta - kamp menüsüne sandık girişi eklenir
- guven: dusuk - "pack horse" eşya adı doğrulanmadı

### 2.18 Yalnız Kılıç Ustası (Lonely Swordsman) rastlantısal düelloları
- islemler: mission.duel_mode <- mission_set_duel_mode (ops.json:10920), quest.slot <- quest_set_slot (:2527)
- native betik: script_set_up_duel_with_troop (module_scripts.py:45864)
- slot: quest.temp_slot (slots.json:2769)
- mod ornegi: warband-opensource-mods/mods/17-nmc-enhanced-module-system/ID files/ID_menus.py:45 (menu_duel_menu)
- zorluk: orta - düello şablonu + rastgele karşılaşma

### 2.19 Payne'in at yarışları
- islemler: agent.speed_limit <- agent_set_speed_limit (ops.json:8291)
- native betik: yok - Native'de at yarışı betiği bulunamadı
- slot: yok - rapor satırı kendi slotunu tanımlamıyor
- mod ornegi: 09-between-empires/SourceCode/module_game_menus.py:11630
- zorluk: zor - yarış turu ve bitiş koşulu elle yazılır
- guven: dusuk - raporun güveni "düşük-orta", Native karşılığı yok

### 2.20 Bölüm I sonrası Dark Avengers ödül avı (isteğe bağlı devam içeriği)
- islemler: quest.start <- start_quest (ops.json:5712), quest.succeed <- succeed_quest (:5738)
- native betik: script_get_dynamic_quest (module_scripts.py:18902), script_abort_quest (module_scripts.py:27252)
- slot: quest.dont_give_again_period (slots.json:2601), quest.target_party (:2737)
- mod ornegi: 09-between-empires/SourceCode/module_dialogs.py:3237
- zorluk: orta - dinamik görev + tekrar verme süresi

### 2.21 Kaynaklar arası çözülemeyen ipucu 3 çelişkisi
- islemler: yok - bu satır mekanik değil, kaynak çelişkisi notu (`docs/meclis/v2/STRES_LND.md:19-20`)
- native betik: yok
- slot: yok
- mod ornegi: yok
- zorluk: kolay - kod gerektirmiyor
- guven: dusuk - çelişki kaynak metinler arasında, kit kanıtı yok

### 3.1 Harita üzerinde parti gizliliği / sızma modu
- islemler: party.icon <- party_set_icon (kit-meta/easy/ops.json:7522), party.extra_icon <- party_set_extra_icon (:7605); gizli/sızma için işlem bulunamadı
- native betik: yok - harita partisini gizleyen Native betiği bulunamadı
- slot: yok
- mod ornegi: 09-between-empires/SourceCode/ID_menus.py:139 (mnu_sneak_into_town_suceeded) ve menus.txt:279-285
- motor siniri adayi: kit op listesinde parti görünürlüğü yok; yalnız ikon işlemleri var (ops.json:7522, :7605) - sızma menü/ikon taklidiyle yapılır
- zorluk: zor - motor desteği olmayan bir mekanik, menü/ikon numarasıyla taklit
- guven: dusuk - doğrudan kanıt yalnız menü adları ve ikon işlemleri

### 3.2 Zindanlarda gizli durum ve öldürme başına EXP bonusu
- islemler: agent.crouch_mode <- agent_get_crouch_mode (kit-meta/easy/ops.json:11726), agent.is_in_line_of_sight <- agent_is_in_line_of_sight (`docs/meclis/v2/STRES_LND.md:38`), party.add_xp_as_reward <- add_xp_as_reward (aynı satır)
- native betik: script_enter_dungeon (module_scripts.py:25946)
- slot: quest.temp_slot (slots.json:2769)
- mod ornegi: 09-between-empires/SourceCode/module_mission_templates.py:8109 (ajan slotu ile takım/durum kontrolü)
- zorluk: orta - dört durumlu makine eğilme + görüş işlemleriyle kurulur

### 3.3 Zindanlarda görünmeden saldırı / arkadan saldırı (backstab)
- islemler: agent.visibility <- agent_set_visibility (kit-meta/easy/ops.json:11712; doc: 0 görünmez, 1 görünür)
- native betik: yok - arkadan saldırı için Native betiği bulunamadı
- slot: yok
- mod ornegi: yok - modlarda agent_set_visibility kullanımı bulunamadı (yalnız header tanımı: 09-between-empires/SourceCode/header_operations.py:1131)
- motor siniri adayi: görünürlük işlemi yalnız ajanın çizilip çizilmesini söylüyor (ops.json:11722), hasar çarpanı vermiyor
- zorluk: zor - vuruş yönü/hasar bonusu için tetik + hasar işlemleri elle birleştirilir
- guven: dusuk - backstab'ın motor karşılığı doğrulanmadı

### 3.4 Praven hapishanesinden Melva'yı kurtarma: Rolf ile gizli kaçış
- islemler: quest.slot <- quest_set_slot (ops.json:2527), quest.succeed <- succeed_quest (:5738)
- native betik: script_enter_dungeon (module_scripts.py:25946)
- slot: quest.target_troop (slots.json:2761), quest.temp_slot (:2769)
- mod ornegi: 09-between-empires/SourceCode/module_dialogs.py:1051 (tc_prison_break konuşma bağlamı), module_constants.py:2251 (slot_troop_will_join_prison_break)
- zorluk: orta - zindan sahnesi + kaçış diyalogları

### 4.1 v1.040'ta standart gerçek zamanlı yakın dövüş ve arena düelloları
- islemler: mission.jump <- set_jump_mission (docs/meclis/v2/STRES_LND.md:36), mission.duel_mode <- mission_set_duel_mode (ops.json:10920)
- native betik: yok - arena akışı Native'de şablon tarafında
- slot: agent.arena_team_set (kit-meta/easy/slots.json:3-4, değer 7)
- mod ornegi: 09-between-empires/SourceCode/module_mission_templates.py:8109-8145 (slot_agent_arena_team_set ile takım atama)
- zorluk: kolay - hazır arena şablonları (module_mission_templates.py:3920 arena_melee_fight, :3993 arena_challenge_fight, :2216 lead_charge)

### 4.2 Sprint, enerji göstergesi ve enerji vuruşu
- islemler: agent.speed_modifier <- agent_set_speed_modifier (kit-meta/easy/ops.json:11670), key.clicked <- key_clicked (:434), game.key_clicked <- game_key_clicked (:461) (`docs/meclis/v2/STRES_LND.md:40`)
- native betik: yok - sprint için Native betiği bulunamadı
- slot: yok - enerji için hazır slot bulunamadı
- mod ornegi: 09-between-empires/SourceCode/module_dialogs.py:2095 (agent_set_speed_limit, 10 km/s)
- motor siniri adayi: agent_set_speed_limit yalnız YZ'yi etkiliyor (ops.json:8301 "Affects AI only"); oyuncu sprinti agent_set_speed_modifier ile yüzde olarak verilmeli
- zorluk: orta - tuş dinleme + yüzde hız + gösterge sunumu

### 4.3 Kahramanlara ve düşmanlara özgü özel savaş becerileri
- islemler: agent.accuracy_modifier <- agent_set_accuracy_modifier (ops.json:11656), agent.speed_modifier <- agent_set_speed_modifier (:11670)
- native betik: yok - beceriye özel Native betiği bulunamadı
- slot: yok
- mod ornegi: yok - modlarda özel beceri kodu bulunamadı
- zorluk: zor - vuruş anı tetiği (docs/bilgi/maden/battle-triggers.md:19 ti_on_agent_hit) ile elle kurulur
- guven: dusuk - "kahramana özgü beceri" için hazır işlem yok

### 4.4 Özel okçu hamleleri, kritik vuruş ve antrenman sınırı
- islemler: agent.accuracy_modifier <- agent_get_accuracy_modifier (ops.json:11419), troop.raise_proficiency <- troop_raise_proficiency (:6217)
- native betik: script_start_training_at_training_ground (module_scripts.py:16575)
- slot: yok
- mod ornegi: 09-between-empires/SourceCode/module_mission_templates.py:22477 (ajan hız sınırı ile antrenman kısıtı)
- zorluk: zor - kritik vuruş için isabet/yön koşulu elle yazılır
- guven: dusuk - kritik vuruş ve "antrenman sınırı"nın kit karşılığı doğrulanmadı

### 4.5 Karanlık Kuvvetler kentinde mahkûm kurtarırken saldırma ve hapishane görevi
- islemler: quest.slot <- quest_set_slot (ops.json:2527), quest.active <- check_quest_active (:784)
- native betik: script_enter_dungeon (module_scripts.py:25946)
- slot: quest.target_troop (slots.json:2761)
- mod ornegi: 09-between-empires/SourceCode/module_dialogs.py:1051 (tc_prison_break)
- zorluk: orta - zindan sahnesi + görev durumu

### 4.6 Gizlilik, tuzak ve yeraltı savaş akışı
- islemler: agent.visibility <- agent_set_visibility (ops.json:11712), mission.jump <- set_jump_mission (docs/meclis/v2/STRES_LND.md:36)
- native betik: script_enter_dungeon (module_scripts.py:25946)
- slot: yok
- mod ornegi: 09-between-empires/SourceCode/ID_menus.py:139-142 (sızma menüleri)
- zorluk: zor - tuzak için hazır işlem yok, tetik + sahne nesnesi elle kurulur
- guven: dusuk - tuzak kısmı kit kanıtıyla desteklenmedi

### 4.7 Düello, turnuva ve boss karşılaşmaları
- islemler: mission.duel_mode <- mission_set_duel_mode (ops.json:10920), mission.jump <- set_jump_mission (docs/meclis/v2/STRES_LND.md:36)
- native betik: script_set_items_for_tournament (module_scripts.py:38789), script_end_tournament_fight (module_scripts.py:35391), script_set_up_duel_with_troop (module_scripts.py:45864)
- slot: agent.tournament_point (slots.json:195)
- mod ornegi: warband-opensource-mods/mods/17-nmc-enhanced-module-system/tournament_scripts.py:503
- zorluk: orta - turnuva ve düello Native'de hazır (module_mission_templates.py:4061 mst_duel_with_lord)

### 4.8 Savaş öncesi silah seçimi, komuta ve savaş sonuç akışı
- islemler: game.battle_advantage <- get_battle_advantage (kit-meta/easy/ops.json:7652)
- native betik: script_select_battle_tactic (module_scripts.py:26283), script_print_casualties_to_s0 (module_scripts.py:15999)
- slot: yok
- mod ornegi: 09-between-empires/SourceCode/module_mission_templates.py:8109 (ajan slotuyla savaş içi seçim)
- zorluk: orta - hazır savaş betikleri + sonuç ekranı
- guven: dusuk - "savaş öncesi silah seçimi" için kit işlemi doğrulanmadı

### 4.9 Yavaş çekim, zayıf nokta ve F ile execution: yalnızca Chapter II/Specials varyantı
- islemler: mission.time_speed <- mission_set_time_speed (ops.json:10892), mission.time_speed_move_to_value <- mission_time_speed_move_to_value (:10905), game.key_is_down <- game_key_is_down (:447)
- native betik: yok - yavaş çekim için Native betiği bulunamadı
- slot: yok
- mod ornegi: yok - hiçbir mod bu işlemi çağırmıyor; yalnız header tanımı var (09-between-empires/SourceCode/header_operations.py:1052)
- motor siniri adayi: kit yorumu "this works only when cheat mode is enabled" diyor (ops.json:10901 ve :10916) - yavaş çekim hile modu olmadan çalışmaz
- zorluk: zor - motor sınırı + zayıf nokta/execution için hazır işlem yok
- guven: dusuk - zayıf nokta ve F ile infaz kısmının kit karşılığı yok
