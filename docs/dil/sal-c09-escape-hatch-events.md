# Kaçış kapısı (`ms { }`) ve tabloya göre olaylar — SAL-C09 / H7 referansı

> Durum: saldırı planı SAL-C09 (H7 belge şeridi, `docs/bilgi/v1-yuzde50-saldiri-plani.md` §6,
> taban `6db0324`). Bu dosya yalnız referanstır: derleyici davranışı iddia etmez, kit kanıtını
> derleyici koduyla yan yana koyar. "Bugün" denen her şey `crates/uw_core` kodundan ve altın
> testlerden; "hedef" denen her şey `docs/meclis/v2/DIL_V1.md` / `docs/ROADMAP.md` H durağından.
> Oyunda denenmiş hiçbir satır bu dosyada kanıt sayılmaz (ölçü: "oyunda denenmedi" tavanı .80).

Kanıt kaynakları (kısaltmalar metinde):

- `KİT-TRG` = `Module_system 1.171/header_triggers.py` (kitin kendi başlığı; saklı dizin, salt-okunur)
- `EVT` = `kit-meta/event_tables.toml` — `py/event_tables.py` üretimi (A0.8/U11); her `ti_*` sabiti için
  tablo + kesinlik (`comment` 41, `inferred` 3, `alias` 1, `unrestricted` 1; toplam 46, çalıştırılarak sayıldı)
- `TI` = `kit-meta/anlam/kancalar/ti.json` — 46 kanca; parametre kanalları (`trigger_param_1..5`), sonuç ve
  `guven` (yüksek 29, orta 16, düşük 1)
- `GAME` = `kit-meta/anlam/kancalar/game.json` + `kit-meta/hooks.toml` — 49 kit `game_*` kancası;
  iki dosyanın kümesi birebir aynı (çalıştırılarak karşılaştırıldı), kanal dağılımı §2.5
- `ENG` = `kit-meta/engine_hooks.toml` — kitin tanımlamadığı 6 motor kancası (kanıt: `rgl_log.txt` uyarısı)
- `KOD` = `crates/uw_core/src/{parse.rs, ast.rs, lower/ms.rs, lower/items.rs, lower/events.rs}`
- `GOLD` = `crates/uw_core/tests/golden/ms_raw_block/` (`input.uw` + `expected.ops`)

---

## 1. Kaçış kapısı: `ms { }`

### 1.1 Ne zaman `ms { }`, ne zaman değil

Sıralama (Anayasa 1–3; ROADMAP H tasarım kararları):

1. Önce kolay katman: kit işlemi bir UW kelimesine/özelliğine bağlanmışsa onu yaz
   (`agent.speed`, `troop.player.add_gold(x)` …). Her kit işlemi böyle bağlanmak zorunda değildir;
   bağlanmamış işlem `ms { }` ile yazılır — bu bir eksiklik itirafı değil, tasarımın kendisidir.
2. UW karşılığı **varken** `ms { }` yazma. Hedef davranış (H2, henüz yok — bkz. §1.5/K1):
   derleyici `ops.json` eşlemesinden "bunun UW karşılığı var: `agent.speed = …`" uyarısı verir
   (U15 sessizlik yasağı). Bugün bu uyarı üretilmez; yazan modcu kendi disiplinine kalır.
3. Ara hesap `ms` içine yazılmaz: aritmetik, çağrı, metin deliği, indeks reddedilir
   ("önce `let`'e hesapla, adını geçir", §1.3). Yani `ms` birmini değil, *değeri hazır* satırı taşır.
4. `ms` mekanik taşımaz: içinde yalnız kit işlem adları vardır; `sprint`, `cooldown` gibi
   modcu kavramları buraya da girmez (Anayasa 2). Diplomacy göçü bunu iki kez kanıtlar (§1.6).

`set_fixed_point_multiplier` yalnız burada serbesttir (G2 çekirdeği kararı): normal UW yolunda
ölçek derleyicinindir, burada modcu motorun kendi sayısıyla çalışır.

### 1.2 Sözdizimi (bugün uygulanan, G2 çekirdeği)

Kaynak: `KOD parse.rs:2542-2547, 2669-2810`; `ast.rs:417-459`; gramer `docs/dil/CORE-v0.md` Ek A.

- Yalnız deyim konumunda: `ms { … }` bir ifade içinde yazılamaz. `ms` adlı değişken hâlâ kullanılabilir
  (`ms = 3`, `ms.x`, `ms(…)`) — bloğu yalnız ardından gelen `{` açar.
- Her satır bir işlemdir; iki yazım aynı düğüme iner ve aynı alçalır:

  ```uw
  ms {
      (agent_set_speed_modifier, a, 120)   // demet biçimi (DIL_V1 §18 örneği)
      set_fixed_point_multiplier(1000)     // çağrı biçimi
  }
  ```

- Önekler: `neg|` ve `this_or_next|` (kitin sırası `this_or_next|neg|op`; tersi de kabul edilir).
  Başka önek derleme hatasıdır. İşlem adı noktalı yol olamaz ("bir kit adıdır, noktalı yol değil").
- Boş blok uyarı verir ("içinde işlem yok: yaz ya da kaldır") ama hata değildir.
- Bilinmeyen işlem adı sessizce düşürülmez: atlas üzerinden denetlenir, yoksa
  "the atlas has no operation '…'" derlemesi durdurur (`lower/ms.rs:5-9`, `checked_op` yolu).
  Aynı yol `lt→neg|ge`, `neq→neg|eq`, `le→neg|gt` normalleştirmesini de uygular — yani `ms`
  içinde `neg|lt` yazmak kitin kendi yazımına iner, ayrıca düşünülmez.
- Satır kitaplığı tutulur: her işlemin kaynak satırı `uw log` eşlemesine girer
  (`lower/ms.rs:40-43`; `GOLD expected.ops` son satırındaki `script_origins`).

### 1.3 Argüman biçimleri

Kaynak: `KOD lower/ms.rs:15-27, 50-127`; sınıflama `parse.rs:2812-2834`.

| Biçim | Örnek | Motor değeri |
|---|---|---|
| Tam sayı | `120`, `-3` | Yazıldığı gibi. Ondalık kabul edilmez (`1.5` → hata; ×1000 artığı sessizce ölçeklenmez, `ms_whole` reddeder) |
| Yüzde | `150%` | `150` (her yerde olduğu gibi) |
| Renk | `#3FA34D` | RGB sayısı |
| Bool | `true` | `1` |
| Metin (yalnız değişmezi) | `"ready"` | `@ready` hızlı dizgesi. Boş `""` reddedilir (kitin `@` hızlı dizgesi `quick_strings.txt`'yi bozar; dizge yazmacı geçir: `s60`) |
| Native yerel | `:dest` | Aynen, varoluş denetimi yok (çevreleyen Native kod tanımlamış olabilir) |
| Kit globali | `$g_cheat_mode` | Aynen, varoluş denetimi yok |
| Yazmaçlar | `reg0`, `s60`, `pos61` | Adlarıyla. Blok içinde bu sözcükler yazmaçtır: `s60` adlı bir UW yereli burada gölgelenir (kitin kendi yazımı) |
| UW adı / yol | `a`, `global.x`, `troop.player`, `a.speed` | Yol çözülür ve motor değeri alınır (`raw=true`): UW sayı yereli tam birime bölünür, getter yolu işlemlerini **önce** üretir |

Reddedilenler (`ms_unsupported` hatası, "compute it into a `let` first"): aritmetik, çağrılar,
metin delikleri (`"{x}"`), indeksler, neg dışı tekli işlemler. Sayı ileriye götürülürken işaret
yalnız tam sayıya uygulanır (`-3` geçerli, `-x` geçersiz).

### 1.4 Normal UW yolundan farkı

- **Aynen basılır.** `emit`'in yeniden yazma geçişleri (boş hızlı-dizge koruması, `call_script`
  tutucusu) `ms` satırlarına uygulanmaz (`lower/ms.rs:10-13`). Blok, motor işleminin bayt bayt
  yazıldığı tek yerdir.
- **Ölçek yok.** Sayılar motorun kendi sayılarıdır; UW'nin ×1000 disiplini burada işlemez.
  Bu yüzden `agent_set_speed_modifier` için `%120` değil ham `120` yazılır ve kesir
  "önce `let`'e hesapla" ile çözülür.
- **Sıra aynen korunur**, her işlem `push` ile yazıldığı sırada çıkar (`ms_block`, `ms.rs:34-48`).

### 1.5 Henüz olmayanlar (H2 tamamlama — SAL-C02 şeridi)

Aşağıdakiler ROADMAP H2 / kayıt-uyumu maddeleridir; çalıştırma anında `lower/ms.rs`'de
**yoktur** (dosya 127 satır; "lock/warn" sözcükleri yalnız yorumlarda geçer):

- UW adı bağlama uyarısı: `:yerel`/`$global` varoluş denetimi ve UW yerelleriyle bağlama (K1).
- Yazmaç/slot sayımı ve U8/K9 çakışma uyarısı; `s64-67`/`pos63` yasağının `ms` içinde denetimi.
- "UW karşılığı var" uyarısı (`ops.json` → kelime eşlemesi; U15).
- `ms` içinde `try_begin` bloğu (H2 metni bunu sayar; `ms.rs`'de `try_begin` geçmez).
- Kayıt uyumu: `ms` içindeki global/slot kullanımının `variables.lock`/`slots.lock`'a işlenmesi.
  Bugün işlenmez — `ms` üzerinden yazılan bir global/slot kilide girmez (sessiz kayıt riski, K1).
- Ayrıca bilinen kod içi K-item: `$` işaretli global, lexer'da `$name` belirteci olmadığı için
  kaynak metninden kurtarma yoluyla çözülür (`parse.rs:2825-2833`); belirteç gelince kurtarma silinir.

### 1.6 Kanıtlı kullanımlar

**Altın test** (`GOLD ms_raw_block/input.uw`, 9 işlem): iki yazım biçimi, iki önek, UW adı
(`a: agent`), `:dest`, `$g_cheat_mode`, `reg0`, `pos61`, `s60` + `"ready"` ve yalnız burada
serbest `set_fixed_point_multiplier(1000)`. Beklenen çıktı `expected.ops`'tedir.

**Gerçek mod göçü** (`examples/c8_dip/features/diplomacy.uw`): iki ayrı zorlama, ikisi de
kapının "kolay katman yetmedi" sınırında kaldığını gösterir:

1. `reg0`/`reg1` çifti cevabı: `script.*` çağrısı tek değer verir, düz `override` gövdesi
   yazmaç yazamaz. Çözüm: sonucu UW ondalıklarıyla tutup ham kodu `ms { (assign, reg0, :result) }`
   ile basmak (dosya başlığı satır 30-39 bunu açıklar).
2. Ham kimlik ölçeği: UW ataması `$players_kingdom`'u ×1000 ile basar; oysa karşılaştırmalar
   ham fraksiyon kimliği ister. Çözüm: `ms { (assign, :f, $players_kingdom) }` — `:f` ham kalır.

**Reddedilen alternatif** (`examples/probes/party_ai/features/dispatch.uw`): `spawn_around`
değer biçimi olmadığı için `ms` ile `reg0` okumak bir yoldu; prob bunu *yazmamayı* seçti ve
çünkü `ms`'in `call_script` tutucu geçişini uygulamaması ayrıca not edildi (dosya içi K-item).

---

## 2. Tabloya göre olaylar

### 2.1 Üç aile

| Aile | Nedir | UW kapısı (bugün) | Kanıt |
|---|---|---|---|
| `ti_*` tetikleri | Kit başlığındaki tetik sabitleri; tabloya ait bir kaydın tetik listesinde koşar | Tabloya göre değişir (§2.2–2.4) | `EVT`, `TI`, `KİT-TRG` |
| `game_*` betik kancaları | Motorun ada bakarak çağırdığı betikler; cevap kanalı var | `on game.<kanca>` (dinleyici) / `override script.game_<kanca>` (sahip) | `GAME`, `ENG`, §2.5 |
| UW içi olaylar | Zaman ve tuş dağıtıcıları, kullanıcı `event`/`emit` | `every`/`after`, `on key.*`, `event`+`emit`+`on <ad>` | `CORE-v0 §4–5, §7`; `KOD lower/events.rs` |

Kapı yönlendirmesi tek yerdedir (`KOD lower/items.rs:980-1038`, `on_item`): tanınan başlıklar
`mission.*`, `scene_prop.<ad>.*`, `key.pressed|released`, `menu.<ad>.enter`, `game.*` ve
kullanıcı olaylarıdır. Bunların dışındakiler "`on …` is not lowered yet" hatası verir —
bu, tablonun kapısı olmadığı anlamına gelir; kilitli olduğu anlamına gelmez (§2.4/K5).

### 2.2 `mission_templates` (21) — kapı: `on mission.<olay>`

Yazım kuralı: `ti_on_<olay>` ya da `ti_<olay>` (önce ilki denenir). Bağlanan ad ilk parametreyi
alır ve istenirse tür yazılır (`a: agent`); kalanlar `trigger.param_2…` yoluyla kit adlarıyla
okunur. `when` tetiğin koşul bloğudur (tutmazsa olay motora kalır). Cevaplı üç olayda cevap
`game.trigger_result = …` ile verilir. Denetim `EVT` üzerinden yapılır: tablosu
`mission_templates` olmayan sabit yanlış kapıda hata verir ve doğru yazımı önerir
(`lower/items.rs:1235-1272`). Şablon içine de aynı kapı: `new mission_template.x { on <olay> … }`
yalnız o şablona konur; buna karşılık başka kayda `on`/`every` yazmak hatadır
(`new_record_handlers`, `items.rs:1440-1455`).

Parametre kanalları `TI`'den (p1 = `trigger_param_1`):

| `ti_*` sabiti | UW yazımı | Parametreler | Sonuç |
|---|---|---|---|
| `ti_before_mission_start` | `mission.before_mission_start` | p1 player | — |
| `ti_after_mission_start` | `mission.after_mission_start` | — | — |
| `ti_tab_pressed` | `mission.tab_pressed` | — | `set_trigger_result 1` tuşu tüketir |
| `ti_inventory_key_pressed` | `mission.inventory_key_pressed` | — | `1` envanter ekranını açtırmaz |
| `ti_escape_pressed` | `mission.escape_pressed` | — | — |
| `ti_battle_window_opened` | `mission.battle_window_opened` | — | — |
| `ti_on_agent_spawn` | `mission.agent_spawn` | p1 agent | — |
| `ti_on_agent_killed_or_wounded` | `mission.agent_killed_or_wounded` | p1 agent (ölen/yaralanan), p2 agent (öldüren), p3 yaralı mı (bool) | — |
| `ti_on_agent_knocked_down` | `mission.agent_knocked_down` | p1 agent (düşen), p2 agent (düşüren) | — |
| `ti_on_agent_hit` | `mission.agent_hit` | p1 agent (hasar alan), p2 agent (veren), p3 number (hasar); ayrıca `reg0` verenin eşyası, `pos0` vurunun yeri/yönü | `set_trigger_result` ≠ 0/büyük ise hasar değişir |
| `ti_on_player_exit` | `mission.player_exit` | p1 player | — |
| `ti_on_leave_area` | `mission.leave_area` | — | — |
| `ti_on_item_picked_up` | `mission.item_picked_up` | p1 agent, p2 item, p3 scene_prop | — |
| `ti_on_item_dropped` | `mission.item_dropped` | p1 agent, p2 item, p3 scene_prop | — |
| `ti_on_agent_mount` | `mission.agent_mount` | p1 agent, p2 agent (at) | — |
| `ti_on_agent_dismount` | `mission.agent_dismount` | p1 agent, p2 agent (at) | — |
| `ti_on_item_wielded` | `mission.item_wielded` | p1 agent, p2 item | — |
| `ti_on_item_unwielded` | `mission.item_unwielded` | p1 agent, p2 item | — |
| `ti_on_multiplayer_mission_end` | `mission.multiplayer_mission_end` | — (yalnız sunucu) | `EVT`'de `inferred` |
| `ti_server_player_joined` | `mission.server_player_joined` | p1 player | — |
| `ti_on_order_issued` | `mission.order_issued` | p1 number (emir), p2 agent | — |

Not: `TI`, `ti_on_agent_hit` için "bazı belgeler 5 parametre yazıyor, başlık esas alındı" der
(`header_triggers.py:27`); 3 parametre + `reg0`/`pos0` kit yazımıdır.

`wait mission.<olay>` de aynı çözümü kullanır (tek ilerletici tetik, `items.rs:1274-1310`).

### 2.3 `scene_props` (10) — kapı: `on scene_prop.<ad>.<olay>`

Yazım kuralı: sabit `ti_on_scene_prop_<olay>` kurularak bulunur (atlas sabiti yoksa hata).
Kaydın kendi tetik listesine eklenir; kit bunları başka yerde koşturmaz. Sahne-prop tetiğinde
koşul bloğu olmadığından `when` gövdeyi açar (`when_cond`). Bağlanan ad p1'i alır — `use`
ailesinde p1 **ajan**, diğerlerinde **prop örneği** olmasıdır (tabloda işaretli).

| `ti_*` sabiti | UW yazımı | Parametreler |
|---|---|---|
| `ti_on_scene_prop_init` | `scene_prop.<ad>.init` | p1 prop örneği |
| `ti_on_init_scene_prop` | — (takma ad; kapı `ti_on_scene_prop_init_scene_prop` kurar, bulunmaz) | p1 prop örneği (`TI`: aynı olay) |
| `ti_on_scene_prop_hit` | `scene_prop.<ad>.hit` | p1 prop örneği, p2 number (vurus hasarı); ayrıca `pos1` vuruş yeri, `pos2.x` saldırgan ajan |
| `ti_on_scene_prop_destroy` | `scene_prop.<ad>.destroy` | p1 prop örneği |
| `ti_on_scene_prop_use` | `scene_prop.<ad>.use` | p1 agent (kullanan), p2 prop örneği |
| `ti_on_scene_prop_start_use` | `scene_prop.<ad>.start_use` | p1 agent, p2 prop örneği |
| `ti_on_scene_prop_cancel_use` | `scene_prop.<ad>.cancel_use` | p1 agent, p2 prop örneği (kullanım örneği kit modüllerinde yok; `TI` güven: orta) |
| `ti_on_scene_prop_is_animating` | `scene_prop.<ad>.is_animating` | p1 prop örneği, p2 number (kalan süre) |
| `ti_on_scene_prop_animation_finished` | `scene_prop.<ad>.animation_finished` | p1 prop örneği |
| `ti_scene_prop_deformation_finished` | — (`on_`'siz; kapı kurulumuyla bulunamaz, K4) | p1 prop örneği |

DIL_V1 §22/A3 hedef türetimi (`ti_on_scene_prop_init → scene_prop.<ad>.scene_prop_init`)
bugünkü kapının yazımıyla (`… .init`) aynı değildir; geçiş §19 göçünde ayrıca kararlaştırılır (K4).

### 2.4 Kapısı olmayan tablolar (kitte var, üst-düzey UW kapısı yok)

Bunlar "yok" değil "henüz bağlanmamış"tır: kayıt şemalarında tetik alanı vardır
(`kit-meta/records/{items,map_icons,simple_triggers,mission_templates,presentations,scene_props}.toml`
içinde `triggers` alanı, `ty="raw"`), ama `on_item` yönlendirmesi bu başlıkları almaz.
H3 şeridi (SAL-C03…C05) bunlara altın yazmayı hedefler.

**`items` (4)** — hedef yazım `on item.<ad>.<olay>` (ROADMAP H3):

| `ti_*` sabiti | Parametreler (`TI`) | Sonuç |
|---|---|---|
| `ti_on_init_item` | p1 agent, p2 troop | — |
| `ti_on_weapon_attack` | p1 agent; ayrıca `pos1` silahın konumu | — |
| `ti_on_missile_hit` | p1 agent (atıcı); ayrıca `pos1` mermi konumu (kullanım örneği yok, güven orta) | — |
| `ti_on_shield_hit` | p1 agent (hasar alan), p2 agent (veren), p3 number (hasar), p4 item (kalkan türü), p5 item (mermi türü) | `set_trigger_result` ile kalkan hasarı belirlenir |

**`map_icons` (1):** `ti_on_init_map_icon` — p1 sahibi party (`TI` güven yüksek,
`module_map_icons.py:76`).

**`simple_triggers` (4):** `ti_simulate_battle` ve `ti_on_party_encounter` **kullanımdan
kaldırılmıştır** (deprecated); yerlerine `game_event_simulate_battle` /
`game_event_party_encounter` betik kancaları geçmiştir (§2.5). İki çıkarım (`inferred`,
`TI` ile çelişkili, K3): `ti_question_answered` (p1 cevap numarası; `TI` tablosu
`mission_templates` ve kullanım `module_mission_templates.py:726` der, `EVT` simple_triggers
der) ve `ti_on_switch_to_map` (`TI` tablo boş + güven düşük + kullanım yok; `EVT` inferred
simple_triggers).

**`any` (1):** `ti_once` bir olay değildir; yalnız bir kez çalışacak tetikte `rearm` alanına
yazılan büyük değerdir (100000000.0, `TI` notu). Kapının `any` tablosunu geçirmesi (§2.2
denetimi) `on mission.once` yazımını kabul eder görünmektedir — altın testi yoktur (K6).

**`presentations` (5)** üst-düzey kapıyla değil, `screen` bloğuyla bağlanır (aşağıda);
tablosu yine de buradadır çünkü sabitler presentation kaydına aittir:

| `ti_*` sabiti | `screen` içinde | Parametreler |
|---|---|---|
| `ti_on_presentation_load` | `on load` | — |
| `ti_on_presentation_run` | `on run` | p1 geçen süre (ms) |
| `ti_on_presentation_event_state_change` | `on event_state_change` | p1 nesne kimliği, p2 değer |
| `ti_on_presentation_mouse_enter_leave` | `on mouse_enter_leave` | p1 nesne kimliği, p2 0 giriş / 1 çıkış |
| `ti_on_presentation_mouse_press` | `on mouse_press` | p1 nesne kimliği, p2 0 sol / 1 sağ / 2 orta |

Bu kapı `EVT`'ye bakmaz; sabiti atlas'ta arar ve yoksa bilinenleri listeler
(`lower/items.rs:213-234`). Bağlanan ad p1'deki overlay'i alır; ekran `presentation.duration = 0`
olana dek açık kalır.

### 2.5 `game_*` kancaları — kapı: `on game.<kanca>` / `override script.game_<kanca>`

İki yazım aynı aileye aittir (DIL_V1 §14): `on game.X` dinleyicidir (Native gövdesinin sonuna
eklenir, cevap veremez — değerli `return` hatadır); `override script.game_X { return … }`
sahiptir (tek sahip, cevabı o verir). Bağlanan ad betiğin ilk parametresini alır
(`store_script_param …, 1`); `game_start` bağlanan ad almaz. Cevabı `reg0` olan kancada
yazmaç dinleyici etrafında saklanır/geri yüklenir (`listener_ops`, `items.rs:1094-1154`).

Kit kancaları: **49** (`GAME` = `hooks.toml`, küme eşitliği doğrulandı). Kanal dağılımı
(`motor_bekler` / `channels`):

| Cevap kanalı | Adet | Kancalar |
|---|---:|---|
| yok (`none`) | 17 | `game_start`, `game_quick_start`, `game_set_multiplayer_mission_end`, `game_enable_cheat_menu`, `game_event_party_encounter`, `game_event_battle_end`, `game_event_buy_item`, `game_event_sell_item`, `game_event_detect_party`, `game_event_undetect_party`, `game_reset_player_party_name`, `game_receive_url_response`, `game_receive_network_message`, `game_multiplayer_event_duel_offered`, `game_on_disembark`, `game_context_menu_get_buttons`, `game_event_context_menu_button_clicked` |
| `set_trigger_result` | 16 | `game_event_simulate_battle`, `game_get_item_buy_price_factor`, `game_get_item_sell_price_factor`, `game_get_troop_wage`, `game_get_total_wage`, `game_get_join_cost`, `game_get_upgrade_xp`, `game_get_upgrade_cost`, `game_get_prisoner_price`, `game_check_prisoner_can_be_sold`, `game_get_morale_of_troops_from_faction`, `game_get_party_companion_limit`, `game_get_quest_note`, `game_get_info_page_note`, `game_get_party_prisoner_limit`, `game_get_skill_modifier_for_troop` |
| `s0` | 5 | `game_get_use_string`, `game_get_console_command`, `game_get_scene_name`, `game_get_mission_template_name`, `game_multiplayer_server_option_for_mission_template_to_string` |
| `result_string` | 3 | `game_get_statistics_line`, `game_get_date_text`, `game_get_money_text` |
| `set_trigger_result`+`s0` | 3 | `game_get_troop_note`, `game_get_center_note`, `game_get_faction_note` |
| `reg0` | 2 | `game_get_cheat_mode`, `game_multiplayer_get_game_type_mission_template` |
| `set_trigger_result`+`reg0` | 1 | `game_get_multiplayer_server_option_for_mission_template` |
| `reg0`+`reg1` | 1 | `game_get_multiplayer_game_type_enum` |
| `result_string`+`set_trigger_result` | 1 | `game_get_item_extra_text` |

Motor kancaları (`ENG`): kit modülü tanımlamaz, motor ada bakarak arar. `on game.X` bunlar
için betiği **üretir** (gövde dinleyicilerden oluşur); cevap kanalları bilinmez (`channels = []`)
— istisna `game_character_screen_requested`: oyunda denenmiş, `set_trigger_result 1` karakter
ekranını açmaz, `0` açar. Altısı: `game_check_party_sees_party`,
`game_get_party_speed_multiplier`, `game_missile_launch` (ok atıldı — oyunda görüldü),
`game_missile_dives_into_water`, `game_troop_upgrades_button_clicked` (görülmedi),
`game_character_screen_requested`. Toplam yazılabilir `game.*` kapısı: 49 + 6 = 55
(`docs/BILGI_DIZINI.md` §E ile aynı sayı).

### 2.6 `ti_*` dışı tetikleyiciler (karıştırmamak için)

- `on key.pressed(k)` / `on key.released(k)`: oyun tuşu (kitte `key_*` sabiti) ya da yeniden
  bağlanabilir oyun denetimi (`gk_*`); tetik eklemez, görev dağıtıcısının içinde koşar.
- `on menu.<ad>.enter`: menü kaydının giriş işlemlerinin sonuna eklenir
  (`menu.start_game_0.enter` karakter yaratmayı atlama yoludur, `CORE-v0 §4`).
- Zaman: üst-düzey `every` oyun saatinde tek basit tetikle, görev saatinde dağıtıcının
  interval-0 tetiğiyle çalışır; bunlar `ti_*` değildir (`CORE-v0 §5`).
- Kullanıcı olayları: `event ad(…)` + `emit ad(…)` + `on ad(…)`; kit olayı değildir,
  kendi dinleyicisinden statik yeniden yayım hatadır (DIL_V1 §10).

---

## 3. K-item'lar (açık noktalar)

- **K1 (`ms` H2 eksikleri):** §1.5 listesi — bağlama/uyarılar, yazmaç-slot sayımı, lock kaydı,
  `try_begin`. Kod kanıtı: `crates/uw_core/src/lower/ms.rs` (127 satır, anahtar sözcükler yalnız
  yorumda). Sahibi: SAL-C02. Ek: `$global` için lexer kurtarması (`parse.rs:2828` kod içi K-item).
- **K2 (45/46 sayısı):** ROADMAP H ve `coverage` hedefi "45 `ti_*`" der; kit kanıtı 46 sabit
  sayar (takma ad `ti_on_init_scene_prop` + olay-olmayan `ti_once` dahil). Hangi ikisinin
  sayıma girmediği adı konmadan "45/45" ölçütü belirsizdir. Sahibi: H3/SAL-C03… entegratör.
- **K3 (tablo çelişkileri):** `ti_question_answered` (`EVT` simple_triggers/inferred ↔ `TI`
  mission_templates, kullanım `module_mission_templates.py:726`), `ti_on_switch_to_map`
  (`TI` boş/düşük ↔ `EVT` inferred simple), `ti_once` (`TI` mission_templates +
  "olay değil" ↔ `EVT` any/unrestricted). Karar `header_triggers.py` + kullanım taramasıyla
  verilmeli; o zamana dek bu üç satırın tablosu "çekişmeli" sayılır. Sahibi: H3.
- **K4 (scene-prop yazımı):** `ti_scene_prop_deformation_finished` (`on_`'siz) ve takma ad
  `ti_on_init_scene_prop`, bugünkü `ti_on_scene_prop_<olay>` kurulumuyla ulaşılamaz.
  Ayrıca DIL_V1 A3 hedef yazımı (`scene_prop.<ad>.scene_prop_init`) bugünkü yazımla
  (`scene_prop.<ad>.init`) çelişir; biri seçilip göç yazılmalı. Sahibi: H3/SAL-C03.
- **K5 (kapısız tablolar):** `items` (4), `map_icons` (1), `simple_triggers` (4) için üst-düzey
  kapı yok; `on item.…` bugün "`on …` is not lowered yet" hatası verir. Kitte tetik alanları
  vardır ama `ty="raw"` — tipli şema (ROADMAP H kararı) gelene dek bu satırlar ancak ham
  kayıt yoluyla yazılabilir. Sahibi: SAL-C03…C05.
- **K6 (`ti_once` kabul yolu):** Görev kapısı denetimi `any` tablosunu geçirir
  (`lower/items.rs:1248`); `ti_once` bir tetik sabiti değil `rearm` değeridir
  (`header_triggers.py:128` bağlamı, `TI` notu). `on mission.once`'nin bugün ne ürettiği
  altın testle doğrulanmalı; üretiliyorsa reddedilmeli. Sahibi: H3.
- **K7 (motor kancaları):** 6 motor kancasının 5'inde giriş/çıkış kanalı bilinmez; `on game.X`
  ile betik üretmek bugün güvenlidir ama cevap semantiği uydurulamaz (`ENG` başlığı bunu söyler).
  Her biri ayrı oyun deneyiyle kanal kazanır. Sahibi: CHECKUP kuyruğu.
- **K8 (parametre güveni):** `TI` parametrelerinin 16'sı orta, 1'i düşük güvendendir
  (çoğunlukla kit gövdesinde kullanım yok, başlık yorumundan okunmuş). Bu satırlarda UW
  bağlanan adın türü yazılırsa tür iddiadır, kanıt değil; oyun/`uw_sim` doğrulaması gerekir.
- **K9 (kapı denetim farkı):** Görev kapısı `EVT`'ye danışır, ekran kapısı atlas sabitine
  bakar (§2.4). Tablo eşlemesi değişirse iki kapı farklı davranır. Tek kaynağa indirme
  H3 işidir.

---

## 4. Kaynakça (bu dosyanın dayandığı kanıtlar)

| Konu | Kaynak |
|---|---|
| `ms` sözdizimi + argümanlar | `crates/uw_core/src/parse.rs:2542-2547, 2669-2834`; `ast.rs:417-459`; `docs/dil/CORE-v0.md` Ek A (`ms`, `ms_op`, `ms_head`, `ms_arg`) |
| `ms` indirme + sınırlar | `crates/uw_core/src/lower/ms.rs` (tamamı); `lower/stmt.rs:366` |
| `ms` altın | `crates/uw_core/tests/golden/ms_raw_block/{input.uw,expected.ops,expected.lock}` |
| Diplomacy `ms` kullanımları | `examples/c8_dip/features/diplomacy.uw` başlık + satır 150-152, 215-221, 250-253, 264-266 |
| Hedef `ms` davranışı (H2) | `docs/ROADMAP.md` H durağı (satır 821, 829); `docs/meclis/v2/DIL_V1.md` §18, §22/A3 |
| Olay–tablo eşlemesi (üretici) | `py/event_tables.py`; çıktı `kit-meta/event_tables.toml` (46 olay) |
| Tetik parametreleri/kanalları | `kit-meta/anlam/kancalar/ti.json` (46 kanca); `json` içindeki `kanit` alanları `header_triggers.py:<satır>` |
| Görev/scene-prop/screen kapıları | `crates/uw_core/src/lower/items.rs:154-234` (screen), `:980-1038` (yönlendirme), `:1227-1310` (mission), `:1431-1509` (kayıt içi), `:1825-1895` (scene_prop) |
| `game_*` kapısı + kanallar | `crates/uw_core/src/lower/items.rs:1040-1154`; `kit-meta/hooks.toml` (49); `kit-meta/anlam/kancalar/game.json` (49); `kit-meta/engine_hooks.toml` (6) |
| Kayıt tetik alanları | `kit-meta/records/{items,map_icons,mission_templates,presentations,scene_props,simple_triggers,triggers}.toml` |
| Dil hedefleri | `docs/meclis/v2/DIL_V1.md` §10 (olaylar), §14 (`game_*`), §22/A3 (ad türetimi); `docs/dil/CORE-v0.md` §4–5 |
