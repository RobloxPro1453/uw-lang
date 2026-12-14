# S2 — Module System tarafı: 10 mekaniğin Native karşılığı (T-217)

Girdi: `docs/meclis/v2/STRES_LND.md:31-40` (M1…M10). Bu sayfa her mekanik için Native kit
(`Module_system 1.171/`) içinde **gerçek** Module System kodu gösterir: en iyi 1-3 yer, o kodun satır sayısı,
orada bilinmesi gereken kavramlar ve mekaniğe yakınlık.

Etiketler: **tam** = mekanik bu kodla neredeyse aynen yazılır · **yakin** = iskelet aynı, eksik parça var ·
**uzak** = yalnız benzer bir kalıp var, mekaniğin kendisi kitde yok.

Sınır: `module_scripts.py` bu ortamda aranamıyor (50 783 satır); hazır betiklerin gövdesi okunmadı, yalnız
kimliği ve çağrı yeri kanıtlı. Bu yüzden aşağıdaki yerler `module_*.py` dosyalarından ve işlem tanımları için
`header_operations.py`'den.

| # | Mekanik | Yakınlık | Güven |
|---|---|---|---|
| M1 | Görev durum makinesi + koşullu diyalog | tam | yüksek |
| M2 | Sayım eşiği + görev ödülü | tam | yüksek |
| M3 | Yoldaş katma + ilişki eşiği | tam | yüksek |
| M4 | Kristalle birleştirme / geri ayırma | uzak | düşük |
| M5 | Krallık savaşı simülasyonu | yakin | yüksek |
| M6 | Sahneli boss odası (zindan) | yakin | yüksek |
| M7 | HUD + beceri açılımı | yakin | yüksek |
| M8 | Gizlilik durum makinesi | uzak | düşük |
| M9 | Sinematik (kamera + zamanlama) | tam | yüksek |
| M10 | Sprint / enerji (tuş + hız) | yakin | yüksek |

## M1 — Light/Darkness seçimi ve koşullu diyalog rotası

**Yakınlık:** tam · **Güven:** yüksek

- `module_dialogs.py:6376-6442` (67 satır) — Lordu konuşurken `store_partner_quest` + görev slotu okuma ile
  görevin hangi aşamada olduğuna bakan diyalog dalları: bir satırda `slot_quest_current_state` 1, başka satırda
  2 olması ayrı cevap üretir; görev bitince `script_end_quest` çağrılır. Kalıcı seçim = görev slotu.
- `module_dialogs.py:22059-22100` (42 satır) — sayaç görev slotunda tutulur: `quest_get_slot` ile okunur,
  `lt`/`quest_slot_ge` ile eşik kontrol edilir, ödül verilip slot geri yazılır (`quest_set_slot`).
- `module_quests.py:13-20` (8 satır) — görev kaydının alanları (id, ekranda görünen ad, `qf_` bayrakları,
  açıklama); görev başlatmanın kendisi `module_scripts.py` içindeki `script_start_quest` sarmalayıcısındadır,
  diyalogdan çağrısı `module_dialogs.py:2501-2516`.

**Bilinmesi gerekenler:** local değişken (`:ad`), global (`$ad`), `reg0…regN` (işlem sonucu ve metne basılacak
sayı), görev slotları (`slot_quest_current_state` = `module_constants.py:1084`, diğerleri `slot_quest_*`),
`try_begin/else_try/try_end`, diyalog satırının koşul listesi ile eylem listesinin ayrı olması, string register
(`s7`, `str_store_troop_name` gibi) ve `{s7}` / `{reg3}` yer tutucuları. İşlemler: `start_quest`
(`header_operations.py:549`), `complete_quest` (:550), `fail_quest` (:552), `quest_set_slot` (:245),
`quest_slot_eq` (:271), `quest_slot_ge` (:284), `check_quest_active` (:101).

## M2 — Zırhçı Alix: 25 Nomad Armor toplama

**Yakınlık:** tam · **Güven:** yüksek

- `module_dialogs.py:19806-19839` (34 satır) — mekaniğin birebir iskeleti: `check_quest_active` + görev
  slotlarından hedef eşya ve adet okunur, `store_item_kind_count` ile oyuncudaki adet sayılır, `ge` ile eşik
  tutulur; teslimde `troop_remove_items` ile eşya alınır, `script_troop_add_gold` ile altın, `add_xp_as_reward`
  ile tecrübe verilir ve `script_end_quest` ile görev kapanır.
- `module_dialogs.py:19841-19880` (40 satır) — aynı kontrolün "eksik getirdim" dalı: `lt` + `gt 0` ile kısmi
  teslim; eksik adet oransal cezaya çevrilir (`val_mul` / `val_div`).
- `module_game_menus.py:14457-14466` (10 satır) — menü tarafındaki kısa biçim: `player_has_item` ile iki eşya
  kapısı, eylemde `troop_remove_item`.

**Bilinmesi gerekenler:** `store_item_kind_count` (`header_operations.py:1216`) eşya kimliği ile çalışır (slot
değil); `troop_remove_items` toplu çıkarır ve sonucu `reg0`'a yazar; altın için hazır betik `script_troop_add_gold`
kullanılır (doğrudan `troop_add_gold` de var, `header_operations.py:611`); tecrübe `add_xp_as_reward` (:461);
görev slotları okuma/yazma M1'deki gibi; `call_script` ile hazır betik çağırma ve `reg0` ile sonuç alma.

## M3 — Görevlerle açılan yoldaş kazanımı + ilişki

**Yakınlık:** tam · **Güven:** yüksek

- `module_dialogs.py:3084-3117` (34 satır) — yoldaşın geri katılması: `is_between` ile yoldaş aralığı,
  `slot_troop_occupation`, `slot_troop_playerparty_history` ve `slot_troop_prisoner_of_party` slotlarına göre
  dallanma; kabul edilince slotlar güncellenir (`troop_set_slot`).
- `module_dialogs.py:5807-5831` (25 satır) — ilişki eşiği: `slot_troop_player_relation` okunur, `ge` ile 20
  eşiği sınanır, seçim sonrası `script_change_player_relation_with_troop` ile ilişki değişir.
- `module_dialogs.py:15542-15548` (7 satır) — görev kabulünde askerin partiye katılması: görev slotundan
  hedef asker okunur, `troop_join` ile oyuncunun partisine alınır; adetli katma için `party_add_members`
  kullanılır (`module_dialogs.py:14949-14953`, 5 satır).

**Bilinmesi gerekenler:** iki farklı kimlik — `trp_player` (oyuncu) ve `p_main_party` (kadro); asker ekleme
partiye, slot okuma/yazma askere; `party_add_members` (`header_operations.py:651`) sonucu `reg0`'a yazar;
`troop_join` (:519) tek askeri partiye katar; `is_between` ile "şu aralıkta mı" kontrolü;
`neg|` ile koşul olumsuzlama.

## M4 — Kristalle birleştirme ve geri ayırma

**Yakınlık:** uzak · **Güven:** düşük

- `header_operations.py:617-630` (14 satır) — envanter slotu işlemlerinin tanımı: slot okuma/yazma, adet
  okuma/yazma ve **modifier** okuma/yazma (`troop_get_inventory_slot_modifier`, `troop_set_inventory_slot_modifier`).
- `module_game_menus.py:1459-1483` (25 satır) — gerçek kullanım yalnız "eşyayı modifier'ıyla envantere ekle"
  biçiminde: `troop_add_item` üçüncü argüman olarak `imod_battered` alır.
- `module_game_menus.py:7891-7896` (6 satır) — `troop_set_inventory_slot`'un yorumlanmış kullanımlarının hepsi
  (`:7895`, `:8251`, `:10814`) satırı boşaltmak için `-1` yazar; kuşandırma örneği yok.

**Bilinmesi gerekenler:** modifier bir tamsayı kimliğidir (`header_item_modifiers.py`), eşya kimliği değildir;
envanter slot numarası `ek_item_0`…`ek_food` / `num_equipment_kinds` ile karışabilir; eşya arama kalıbı
`troop_get_inventory_capacity` + `try_for_range` + `troop_get_inventory_slot` (`module_dialogs.py:1162-1172`,
11 satır).

**Not (güven: düşük):** `troop_set_inventory_slot_modifier` ve `troop_get_inventory_slot_modifier` kitin hiçbir
`module_*.py` dosyasında **yorumsuz kullanılmıyor** (yalnız tanım satırları var). "Kristali yükselt, sonra geri
ayır" mekaniğinin birebir kanıtı Native'de yok; birleştirme mantığı ve geri alma kitden değil, kendi kodumuzdan
yazılmalı. Eşyayı modifier'ıyla ekleme kanıtlı, mevcut modifier'ı değiştirme kanıtsız.

## M5 — Lordlar, kral ve krallık savaşları

**Yakınlık:** yakin · **Güven:** yüksek

- `module_simple_triggers.py:669-722` (54 satır) — 24 saatte bir çalışan simple trigger'ın (`:209`) krallık
  çiftleri döngüsü: `faction_slot_eq` ile aktiflik, `faction_get_slot`/`faction_set_slot` ile ateşkes ve
  kışkırtma günleri, savaş durumu `store_relation` + `lt 0` ile okunur, savaş hasarı slotu her tur artırılır.
- `module_dialogs.py:3661-3690` (30 satır) — oyuncunun savaş ilanı: ilişki `store_relation` ile okunur,
  onaydan sonra hazır betik `script_diplomacy_start_war_between_kingdoms` `call_script` ile çağrılır.

**Bilinmesi gerekenler:** siyaset çoğunlukla `module_scripts.py` içinde (aranamıyor), bu yüzden yalnız çağrı
yerleri kanıtlı; simple trigger durum tutmaz, iki alanı vardır: kontrol aralığı + işlem bloğu
(`module_simple_triggers.py:12-18`); krallık çifti başına slotlar `slot_faction_*_with_factions_begin` tabanı +
krallık kimliği ile hesaplanır (indeks aritmetiği!); `fac_player_supporters_faction` oyuncunun krallığı; savaş
ölçütü "ilişki < 0"; `try_for_range` ile çift döngü ve `neq` ile kendini atlama; `store_relation`
(`header_operations.py:1232`), `faction_set_slot` (:241).

## M6 — Mağaradaki sahneli boss odası

**Yakınlık:** yakin · **Güven:** yüksek

- `module_game_menus.py:13994-14071` (78 satır) — sığınak saldırısı: şablon kimliğine göre sahne seçilir,
  `modify_visitors_at_site` + `reset_visitors` ile giriş noktalarına düşman yerleştirilir, sonra
  `set_jump_mission` + `jump_to_scene` + `change_screen_mission` ile sahneye geçilir.
- `module_mission_templates.py:1907-1977` (71 satır) — hedef görev şablonu: giriş noktaları ve takımlar
  (mtef_team_0/1), `ti_on_agent_spawn` ile takım düzeltme, `ti_tab_pressed` ile çıkışı engelleme, 1 sn'lik
  tetikte `store_mission_timer_a` + `main_hero_fallen` / `num_active_teams_le` ile bitiş, `jump_to_menu` +
  `finish_mission`.
- `module_scene_props.py:645-668` (24 satır) — yıkılabilir zindan kapısı gibi sahne nesnesi: `sokf_destructible`
  bayrağı, `ti_on_init_scene_prop` ile can puanı, `ti_on_scene_prop_destroy` ile ses/parçacık ve yıkan ajan.

**Bilinmesi gerekenler:** görev şablonu bir demet (giriş noktaları, tetikler) olarak yazılır; tetik satırı
"aralık, koşul, `ti_*` tipi" üçlüsüdür; `set_jump_mission` (`header_operations.py:984`), `change_screen_mission`
(:1088), `finish_mission` (:982); sahne nesneleri `module_scene_props.py` içinde tanımlanır ve kendi tetiklerini
taşır (`ti_on_scene_prop_destroy` yalnız orada geçerli, `header_triggers.py:50`); giriş noktası doldurma
`set_visitor` / `modify_visitors_at_site`; `mission_enable_talk`, `set_party_battle_mode` gibi yardımcı işlemler.

## M7 — HUD, durum göstergeleri + beceri açılımı

**Yakınlık:** yakin · **Güven:** yüksek

- `module_mission_templates.py:953-966` (14 satır) — HUD açma/kapama kalıbı: `game_key_clicked, gk_view_orders`
  ile `start_presentation`, ayrıca 0.1 sn'lik tetikle açık sunumun verisini güncelleme.
- `module_presentations.py:9796-9838` (43 satır) — savaş HUD'u: `ti_on_presentation_load` içinde
  `set_fixed_point_multiplier, 1000`, `create_text_overlay` ile yazı, `overlay_set_position` / `overlay_set_size`
  ile yerleştirme; ekran koordinatları 1000'e göre fixed point.
- `module_game_menus.py:1419-1420` (2 satır) — beceri açılımı: `troop_raise_skill` ile beceri artırma
  (`header_operations.py:605`); deneyim `add_xp_to_troop`, özellik `troop_raise_attribute`.

**Bilinmesi gerekenler:** sunum (presentation) = `ti_on_presentation_load` + `ti_on_presentation_run` +
`ti_on_presentation_event_state_change` üçlüsü; overlay kimlikleri global değişkende tutulur; fixed point
çarpanı 1000 seçilirse 1 birim = 1/1000 ekran; string register ile metin (`str_store_...` + `s`); çubuk için
`overlay_set_size`; süre `presentation_set_duration`. **Eksik:** enerji çubuğu ve "Battle Cry" gibi oyuna özel
göstergenin kitde örneği yok; sunum iskeleti kurulup değerler kendi slotlarımızda tutulmalı.

## M8 — Zindanda gizli durum (Hidden/Attention/Exposed/Alert) ve 1,5× EXP

**Yakınlık:** uzak · **Güven:** düşük

- `module_game_menus.py:5727-5751` (25 satır) — kılık değiştirip şehre sızma: alarm slotu ve adam sayısından
  yakalanma şansı hesaplanır, başarıda `$sneaked_into_town` işaretlenir ve `$g_mt_mode` `tcm_disguised` yapılır.
- `module_mission_templates.py:1618-1670` (53 satır) — `town_center` görevi bu moda göre dallanır: mod
  `tcm_default` / `tcm_disguised` / `tcm_escape`, envanter ve sekmeyle çıkış izni moda bağlı.
- `module_mission_templates.py:1795-1829` (35 satır) — gizli görevin bitişi ve zindan anahtarı: kaçan/yakalanan
  yoldaş slotu yazılır, `ti_on_agent_killed_or_wounded` içinde ölen gardiyan ve öldüren oyuncu karşılaştırılır.

**Bilinmesi gerekenler:** durum makinesi global değişkenle (`$g_mt_mode`) kurulur, her değer bir sabittir
(`tcm_*`); `ti_on_agent_killed_or_wounded` tetiğinin parametreleri (`store_trigger_param_1/2`) ile ölen/öldüren
ayrılır; takım değiştirme `agent_set_team` (`module_mission_templates.py:1593-1611`).

**Not (güven: düşük):** mekaniğin çekirdeği olan eğilme ve görüş hattı kitde **yorumsuz kullanılmıyor**:
`agent_get_crouch_mode` / `agent_set_crouch_mode` (`header_operations.py:1132` çevresi) ve
`agent_is_in_line_of_sight` (:916) yalnız tanımlı. Dört durum (Hidden/Attention/Exposed/Alert) ve 1,5× EXP
örneği kitde yok; bu yüzden yakınlık uzak. Kanıtlı parçalar: mod değişkeni, takım atama, öldürme tetiği, mesafe
(`get_distance_between_positions`) ve ödül tecrübesi (`add_xp_as_reward`).

## M9 — Açılışta Zendar tavernası ve kâbus anlatısı

**Yakınlık:** tam · **Güven:** yüksek

- `module_mission_templates.py:4420-4438` (19 satır) — sinematiğin kurulumu: `ti_after_mission_start` içinde
  durum değişkeni `$g_wedding_state` sıfırlanır, müzik `play_track` ile başlar, HUD kapatılır.
- `module_mission_templates.py:4509-4549` (41 satır) — kamera zinciri: `mission_cam_set_mode` ile manuel kameraya
  geçiş, `mission_cam_set_position` ile anlık yerleştirme, `mission_cam_animate_to_position` ile süreli kaydırma,
  `mission_cam_animate_to_screen_color` ile kararma; her adım `store_mission_timer_a` + `ge` ile zamanlanır ve
  durum değişkeni bir artırılır.
- `module_mission_templates.py:4663-4698` (36 satır) — kapanış: `particle_system_burst` ile efekt, son karede
  `show_object_details_overlay` + `finish_mission`.

**Bilinmesi gerekenler:** pozisyon register'ları `pos1` ve `init_position` / `position_set_*` /
`position_rotate_*` ile kurulur; kamera modu `mission_cam_set_mode` (`header_operations.py:1049`); zaman
`store_mission_timer_a` (saniye) ile okunur, tetiğin ilk sütunu tekrar aralığıdır; durum makinesi global
değişkende tutulur; renkler 0xAARRGGBB tamsayıdır. Tavernaya giriş örneği `module_game_menus.py:5215-5217`
(3 satır): `set_jump_mission` + `jump_to_scene` + `change_screen_mission`.

## M10 — Sprint, enerji göstergesi ve enerji vuruşu

**Yakınlık:** yakin · **Güven:** yüksek

- `module_mission_templates.py:953-966` (14 satır) — tuş okuma ve 0.1 sn'lik tetik: `game_key_clicked` ile
  tuşa basıldığı kare yakalanır, aynı kalıp periyodik güncelleme için kullanılır.
- `module_presentations.py:43-58` (16 satır) — sunum içinde tuş: `ti_on_presentation_run` içinde
  `this_or_next|key_clicked …` zinciri; sunumun kendi tuşlarını böyle okur.
- `module_mission_templates.py:14612-14618` (7 satır) — hız değiştirme: `agent_set_speed_modifier` ile ajanın
  hızı yüzde olarak değiştirilir (100 = normal, 150 = %50 hızlı; `header_operations.py:1128`).

**Bilinmesi gerekenler:** iki tuş yolu var — görev tetiğinde `game_key_clicked` / `key_clicked`
(`header_operations.py:71-73`), sunumda `key_clicked`; hız yüzde tamsayı, fixed point değil; enerji miktarı
kendi global/slot değişkenimizde tutulmalı ve çubuk olarak bir sunumda çizilmeli (`create_text_overlay` +
`overlay_set_size`, M7'deki iskelet); basılı tutma ile tek kare tıklama farkı: `key_is_down` / `game_key_is_down`
sürekli basılıyı verir, `*_clicked` yalnız o kareyi. **Eksik:** enerji harcama/kazanma kuralının kitde örneği
yok.

## Kapsam dışı / kanıt bulunamayanlar

- `troop_set_inventory_slot_modifier`, `troop_get_inventory_slot_modifier`: yalnız `header_operations.py:628-630`,
  hiçbir `module_*.py` dosyasında yorumsuz kullanım yok (M4).
- `agent_get_crouch_mode` / `agent_set_crouch_mode`, `agent_is_in_line_of_sight`: yalnız tanım (M8).
- `module_scripts.py` gövdesi okunamadı; `script_start_quest`, `script_end_quest`,
  `script_diplomacy_start_war_between_kingdoms`, `script_change_player_relation_with_troop` gibi hazır betiklerin
  içi değil, yalnız çağrı yerleri kanıtlı.
