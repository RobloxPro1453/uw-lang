# Lua (Warband-Lua-Examples) karşılaştırması ve UW dersleri

> Görev: **M02 [A] P2 — Lua (Warband-Lua-Examples) karşılaştırması** (19 Aralık 2026). Yalnız belge yazıldı; kod, `kit-meta`, kit, `examples/` ve `ROADMAP.md` değişmedi. ROADMAP'e adaylar yalnız öneridir (§6).
> Kanıt etiketleri: **[KLON]** `_yerel/acikkaynakarastirma/repolar/warband-lua-examples/<dosya>:<satır>` (bu turda okundu/sayıldı); **[ÖRNEK]** bizim `examples/` ya da `crates/uw_core/std/` satırı; **[TASARIM]** `docs/meclis/v2/DIL_V1.md` satırı; **[RAPOR]** `docs/acikkaynakarastirma/repolar/warband-lua-examples.md` ya da `docs/bilgi/WSE2.md`; **[KOD OKUMASI]** oyunda doğrulanmamış çıkarım.
> **Lisans:** Klon kökü **MIT** (`LICENSE:1-21`, "Copyright (c) 2025 kumpuu"); üç `json.lua` kopyası **rxi MIT** başlığını taşır (`singleplayer/native_demo_mod/lua/json.lua:1-21`). `msfiles/header_*.py` (104 `.py`) topluluk/Module System kökenli görünür, lisansı belirsiz → **kullanılmadı**. Bu belgede **örnek kod kopyalanmadı**; yalnız kısa alıntı/karşılaştırma ve kendi yazdığım UW taslakları var. `THIRD_PARTY_NOTICES.md` depoda yok ve kod alınmadığı için değiştirilmedi; ileride MIT kod uyarlanırsa kumpuu/rxi atfı oraya yazılmalı.

## 1. Kısa hüküm

- **Lua örnekleri bir mod değil, WSE2 Lua API'si için referans korpus:** iki alan var — tek oyunculu `native_demo_mod` (`lua/` klasörünü `Modules/Native/lua` altına kopyalama yönergesi, `singleplayer/native_demo_mod/lua/readme.md:7-10`) ve Napoleonic Wars dedicated multiplayer (`multiplayer/lua/README.md:1-4`, "standalone değil"). İkisi de **WSE2 ister**; çalıştırmak için modül/menü/`module.ini` kurulumu gerekir [RAPOR:16,47].
- **Sayılar (bu turda klonda sayıldı):** `git ls-files` 153 dosya; 36 `.lua` = 9.864 satır (`splitlines`; rapor 9.842 diyor, sayım yöntemi farkı), 104 `.py` (çoğu `msfiles/header_*.py`), 13 diğer (6 `.json`, 3 `.bmp`, 3 `.md`, `LICENSE`); `.lua`ların 3'ü gömülü `json.lua`, kalan **33 dosya 8.409 satır**. Otomatik test/CI yok. Klon SHA `1d44b91a4f58ce726bbc930070b8d586caad158e` (`2026-09-13`, "guard hot reload against event error").
- **UW nerede açık ara önde:** olay bağlama (`on`/`every`/`after`/`wait`), tipli oyuncu/parti/asker/eşya işlemleri, kayıt güvenliği (kilitler + `KAYIT KIRAR` + `uwstore`), kütüphane sınırı (`import`, `_` özel), derleme zamanı hata denetimi. Lua'nın karşılıkları ya elle yazılmış 60–340 satırlık çerçeveler (`event_mgr.lua`, `timeout.lua`, `menu.lua`, `savegame_mgr.lua`) ya da derleyicinin görmediği dinamik tablolar.
- **Lua nerede önde:** anında yeniden yükleme (hot reload, `hot_reload.lua:34-68`), çalışma zamanında dosya okuma/yazma ve JSON (`io.open`, `json.lua`), dinamik veri tabloları ve metatable'lar (`prop_group_mgr.lua:1-55`, `settings.lua:47-68`, `menu.lua:230-262`), harici kütüphaneler (`lanes`, `lsqlite3`, `regex`), çalışma zamanında hesaplanan zamanlayıcı süresi (`timeout.add(ms, cb)`).
- **Bedel:** Lua tarafında `pcall` tüm korpusta **4**, `assert` **6**, `error(` **2**; tipler derlenmez, yazım hataları çalışma zamanına düşer. UW tarafında tip/ölçek/yazmaç/olay yeri derleme zamanında denetlenir [TASARIM:§0, §4, §10, §16-17]. UW'nin bedeli yavaş geri besleme: `uw build examples/alex` debug iki koşuda **38,8–40,6 s**, kit payı **%85–87** [RAPOR: `docs/bilgi/DERLEME_SURESI.md:1-20`; bu turda yeniden ölçülmedi].

## 2. Kaynak ve lisans tablosu

| Kaynak | Ne | Lisans | Bu turda |
|---|---|---|---|
| `kumpuu/Warband-Lua-Examples` klonu (`1d44b91`) | WSE2 singleplayer + NW dedicated Lua örnekleri | **MIT** (kumpuu); `json.lua` rxi MIT; `msfiles/header_*.py` kökeni belirsiz | 36 `.lua` / 9.864 satır; 65 `event_mgr.subscribe` çağrısı; 141 farklı `game.*` üyesi; 22 farklı `game.op.*` işlemi; 28 farklı `require` hedefi [KLON: bu turda Python sayımı] |
| `docs/acikkaynakarastirma/repolar/warband-lua-examples.md` | Depo raporu | — | olay→tetik eşlemesi, hot reload, MD5 yan dosya, güvenlik uyarısı [RAPOR:14-26,30-38,50] |
| `docs/bilgi/WSE2.md` (M01) | WSE2 envanteri ve hedef profili | WSE2 SDK lisanssız | Lua ayrı runtime köprüsü, hedef profiline "Lua kelimesi" olarak girmez [RAPOR:121,158] |
| `docs/meclis/v2/DIL_V1.md`, `docs/VISION.md` | UW v1 tasarımı ve sahibinin kararları | — | hedef düz Warband 1.174 [VISION:85]; tipler/olaylar/kayıt/hata modeli [DIL_V1:§4,§10,§15,§17] |
| Bizim `examples/` + `crates/uw_core/std/` | Mevcut UW kodu | PolyForm-Noncommercial (proje) | karşılaştırma örnekleri [ÖRNEK] |

## 3. Örnek kalıplar ve UW karşılıkları

### 3.1 Olay ve tetik bağlama

- **Lua çerçevesi:** `event_mgr.subscribe(event_id, [meta], callback)` tek bir "ana" motor tetiği kaydeder, kendi tablosunda çok dinleyici tutar. Olay kimliği **metindir**: `ti_*`, `timer_x.y`, `itm_<ad>:ti_*`, `spr_<ad>:ti_*`, `script_<ad>`, `game_event_<ad>`, `key_<ad> down=key_shift`, `world_key_*` [KLON: `singleplayer/native_demo_mod/lua/event_mgr.lua:1-78`]. Şablon filtresi `meta` ("mst_x, net_sp") sarmalayıcı üretir (`:214-227`); ağ seviyesi 4 değerli (`net_sp/net_host/net_client/net_dedi`, `:188-202`).
- **Uygulama:** `game.const.triggers[event_id]` metinle aranır; tüm şablonlara `game.addTrigger(i, const, 0, 0, cb)` konur (`:97-115`), eşya/sahne nesnesi `addItemTrigger`/`addScenePropTrigger` (`:117-127`), script kancası `game.hookScript` (`:129-135`), tuş kombinasyonu her karede `game.key_clicked`/`game.key_is_down` ile yoklanır (`:137-185`). Dünya haritası için `game.OnWorldTrigger` ayrı bir kapıdır (`:326-340`); `world_key_*` aslında "her karede tuş yokla"dır (`:180-181`).
- **Dikkat:** `dispatch` dinleyicileri `pairs` ile döner (`:241-247`) — Lua'da `pairs` sırası tanımsızdır, yani aynı olaya bağlı iki dinleyicinin çalışma sırası garanti değildir [KOD OKUMASI]. Çok oyunculu sürüm daha kısadır (155 satır): meta/ağ filtresi, dünya zamanlayıcıları ve tuş katmanı yoktur (`multiplayer/lua/event_mgr.lua:41-106`).
- **UW karşılığı (gerçek kod):** olay yerleşimi derleme zamanında türden çözülür; dinleyici sırası import sırasıdır [TASARIM:§10]. Örnekler:
  - `on game.start { ... }` ve `on menu.start_phase_2.enter { ... }` [ÖRNEK: `examples/alex/main.uw:33-51,62-72`];
  - `every 1 second { ... }`, `every frame { ... }`, `every 12 hours { ... }` [ÖRNEK: `examples/company/features/hud.uw:210-217`, `world.uw:183-199`, `battle.uw:196-274`];
  - koşullu dinleyici: `on mission.agent_killed_or_wounded(dead: agent) when dead.troop_id == troop.alex_father and scene_flow != none { scene_flow.cancel() }` [ÖRNEK: `examples/farewell/features/farewell.uw:68-70`];
  - `when player.agent.is_alive { on mission.agent_killed_or_wounded(...) { ... } }` [ÖRNEK: `examples/parite_3/features/morale.uw:86-90`];
  - sade tetik: `on simple_trigger.party_encounter { ... }` [ÖRNEK: `examples/probes/record_triggers/features/simple_events.uw:6-16`].
- **Karar:** UW'de **daha kolay ve daha güvenli**; yazım hatası derlemede durur, sıra belirlidir. Lua'nın kazandığı yer: çalışma zamanında listeye dinleyici ekleme/çıkarma ve `meta` ile ağ/şablon filtresi (UW v1 tek oyunculu; ağ yok). Lua'daki harita/şablon başına dinleyici kaydırma (aşağıda §3.9 `map_scripts.lua`) UW'de derleme zamanı `when` ile yapılır; dinamik harita betiği yükleme karşılığı yoktur.

### 3.2 Döngüler, zamanlayıcılar, akışlar

- **Lua zamanlayıcı kuyruğu:** `timeout.lua` (65 satır) `game.store_mission_timer_a_msec()` tabanlı bir geri çağırma dizisi tutar; `add`, `next_frame` (0,1 ms gecikmeli), `add_script`, `cancel`; `ti_before_mission_start` kuyruğu sıfırlar, `timer_0` her karede `tick` çağırır [KLON: `singleplayer/native_demo_mod/lua/timeout.lua:1-65`]. `settings.lua` yazmayı 5 saniye geciktirir (`timeout.add(5000, ...)`, `:60-66`). Dünya haritasında `world_timer("once"|gün, id, callback)` ayrı bir tablodur; durum `storage` ve `trigger_date` olarak `savegame_mgr` ile diske yazılır [KLON: `event_mgr.lua:266-323`], örnek `world_map.lua:1-45`.
- **Dikkat [KOD OKUMASI]:** `timeout.lua:64` görev başında tüm kuyruğu siler; `settings.lua` debounce zamanlayıcısı bu kuyruktaysa görev değişiminde 5 saniyeye kalan ayar yazımı düşer. Ayrıca `timeout.next_frame` yorumu "0,1 ms" der (`:44-47`) — `store_mission_timer_a_msec` ms ise bir sonraki tick'i beklemek anlamına gelir; oyunda doğrulanmadı.
- **UW karşılığı (gerçek kod):**
  - `every 1 second { ... }` / `every frame { ... }`, oran: `player.stamina += 15 per second` [ÖRNEK: `examples/alex/features/stamina.uw:3-14`];
  - akış (`wait`): `fn farewell(father: agent) { ... wait 3 seconds ... wait until not vn.open ... }`, çağrı `scene_flow = start farewell(f)` ve iptal `scene_flow.cancel()` [ÖRNEK: `examples/farewell/features/farewell.uw:45-70`];
  - döngü içinde `wait`: `for i in 1..4 { display.message(...); wait 2 seconds }`, `wait 1 day` ve `counting.cancel()` [ÖRNEK: `examples/probes/wait_probe/main.uw:10-31`];
  - gecikmeli tek sefer: `sty_captain_letter = after 2 days { ... }` [ÖRNEK: `examples/company/features/story.uw:107-115`], `wld_contract_due = after 2 days { ... }` [ÖRNEK: `examples/company/features/world.uw:249-258`].
- **UW'nin sınırı:** `after` süresi derleme zamanında görünür bir süre olmalı; koşu sırasında hesaplanan "X gün sonra" için `after` kullanılamaz, `every` yoklaması ya da `wait until` gerekir [ÖRNEK: `examples/company/features/contracts.uw:16-18`; akış değişkeni örneği `examples/company/features/camp.uw:30-54`]. Lua `timeout.add(runtime_ms, cb)` bunu anında kabul eder. Ayrıca Lua `next_frame`/`add_script` ile kit betiğini gecikmeli çağırır (`timeout.lua:44-51`); UW'de akış içinde `wait` + doğrudan çağrı yazılır. **Lua burada zamanlama esnekliğinde önde.**
- **Kayıt:** Lua dünya zamanlayıcıları elle `savegame_mgr`'a serialize edilir (`event_mgr.lua:297-323`). UW'de haritada başlarken akış kayda girer, `flows.lock` kuşağı bekleyen örnekleri yüklemede iptal eder + günlük yazar [TASARIM:§11]. UW'de **daha kolay ve güvenli**.

### 3.3 Tablo, veri ve kendi türleri

- **Lua tabloları:** sınırsız iç içe tablo, metatable, JSON (`json.lua` rxi MIT), dosyadan okuma. Örnekler: `prop_group_mgr.lua:1-55` JSON grup biçimini (`root/childs/scale/rotate/translate/slots`) bellekte ağaca çevirir (`:10`, `:166` `io.open`); `stats_cfg.lua:1-80` SQL tablo tanımını metin/tablo olarak taşır; `height_map.lua:22-70` `contour_map_tmp[x][y]` 2B tablo kurar; `settings.lua:47-68` `__index`/`__newindex` metatable'ı ile `settings.clock.state` yazımını alan erişimine çevirir; `menu.lua:230-262` aynı hileyle overlay alanlarını `game.execOperation("overlay_set_"..k, ...)` çağrısına bağlar.
- **UW karşılığı (gerçek kod):** sabit boyutlu, kayda dayanıklı türler:
  - `var nums: list[10]` + `for i in 0..nums.length` [ÖRNEK: `examples/alex/features/sort.uw:3-21`];
  - `class Camp max 4 { nights = 0; owner: troop; label: text; home: pos; stock: list[3]; ... }`, örnek `Camp(...)`, `for c in Camp where c.tired()`, `k.free()` [ÖRNEK: `examples/probes/tut_g2_e12/class_tut/main.uw:7-41`; `class` sınırları [TASARIM:§8]];
  - `class BannerState max 8`, `class NoticeQueue max 1` [ÖRNEK: `examples/parite_3/features/morale.uw:8-45`, `examples/parite_1/features/deny_terms.uw:23-27`];
  - dosya/JSON yerine **derleme zamanında üretilmiş UW verisi**: `examples/alex/lib/map_zones.uw:1-36` ("GENERATED by UW Studio Map Editor 2.0 — pure UW spatial data").
- **Karar:** UW'de günlük sınırlı veri (sabit liste, sınıf havuzu) **daha kolay ve güvenli** — kilit sütunu, kayıt, aralık kırpma derleyicinin işi. **Dinamik/derin JSON ve dosya verisi UW'de yok** (motorun dosya okuma işlemi + Lua köprüsü WSE2'ye özgü); Lua açık ara esnek. UW için doğru yol veriyi derleme zamanında `.uw` üretmek (`map_zones.uw` kalıbı); çalışma zamanı JSON okuyucusu eklemek dil değil, araç/Studio işi olurdu.

### 3.4 Oyuncu, parti, asker, eşya işlemleri

- **Lua:** her şey `game.*` tablosunda metinle çağrılır; `game.op.<ad>` (22 farklı işlem, 58 çağrı), `game.call_script` (22 çağrı), yazmaçlara elle erişim (`game.sreg[40] = msg; game.call_script(game.script.send_colored_chat_s40, ...)`, `singleplayer/native_demo_mod/lua/util.lua:351-354`). `frigate.lua:5-61` `for inst in game.propInstIt(...)`, `game.op.prop_instance_is_valid(inst)`, `game.call_script(...)` → `game.reg[1]`/`game.reg[2]` → `scene_prop_set_slot(...)` zinciri kurar; `:83-94` script kancasında `game.preg[57]`/`preg[58]` değerlerini elle saklayıp geri yazar. `battle_toys.lua:17-76` vektör/dot/cross/lerp ile çarpışma hesabı yapar, `:79-110` `timer_0.1` aboneliğinde mermi atar.
- **UW karşılığı (gerçek kod):** türlü alıcılar, sonuç döndüren çağrılar, kitte olan adlar:
  - `player.raise_attribute(...)`, `player.add_gold(300)`, `player.add_item(item.sword_medieval_a)`, `player.equip_items()`, `player.relocate_near_party(party.town_6, 1)` [ÖRNEK: `examples/alex/main.uw:33-51`];
  - `for i in 0..player.num_companion_stacks { let t = player.stack_get_troop_id(i); ... player.stack_get_size(i) }` [ÖRNEK: `examples/company/features/economy.uw:86-95`];
  - `party.main_party.add_members(troop.wld_road_warden, 2)` [ÖRNEK: `examples/company/features/world.uw:232-235`];
  - `for a in agent where a.is_alive and a.is_human and game.teams_are_enemies(a.team, mine)` [ÖRNEK: `examples/company/features/battle.uw:235-240`];
  - kit betiği cevabı: `script.party_calculate_strength(p, 1)` / `p.cached_strength` [ÖRNEK: `examples/company/features/hud.uw:113-118`]; ölçek uyarısı: `script.game_get_total_wage() * 1000` ("×1000 puts it back in the language's scale", `economy.uw:102-107`).
- **Karar:** UW **çok daha kolay**; `reg`/`preg`/`sreg` karışıklığı, slot numarası ve ×1000 ölçeği derleyicidedir [TASARIM:§0.5, §4.2]. UW'nin pürüzü: kit betiği/globali dönüş ölçeği atlas tam değilse elle `* 1000` gerebilir; bu `DIL_V1 §4.2`'nin çözmeyi hedeflediği sınıftır. Lua `game.execOperation("overlay_set_"..k, ...)` gibi dinamik adla işlem çağırabilir; UW'de adlar kittendir, eksik işlem `ms { }` kaçış kapısıyla yazılır [TASARIM:§18].

### 3.5 Arayüz (UI)

- **Lua:** `game.addPrsnt({ id, flags, triggers = { [game.const.ti_on_presentation_load] = function() ... end, ... } })` ile sunum kurulur (`clock.lua:5-61`, `center_dot.lua:6-25`, `console.lua:52-257`). `menu.lua` (523 satır) kullanıcı tablosundan (`text/btn/checkbox/combo/slider/section/line`) overlay üretir; kaydırma kabı `create_text_overlay("", tf_scrollable_style_2)`, `overlay_set_area_size`, `set_container_overlay` ile elle kurulur (`:117-200`); öğe alanları metatable ile `overlay_set_*` işlemine yansıtılır (`:230-262`); `event_state_change` önce öğenin `OnChange`'ini sonra menünün `callbacks.OnChange`'ini çağırır (`:478-495`). `root_menu.lua` modüllerin buton eklediği ortak menüdür; `J` tuşu açar (`:82-88`). Bir presentation düştüğünde yeniden açan "bekçi" zamanlayıcı iki modülde de var (`clock.lua:63-70`, `center_dot.lua:27-34`).
- **UW karşılığı (gerçek kod):** `var who: ui` + `screen talk { on load { ... ui.panel(...) ... ui.mesh_with_tableau_material(...) ... } on event_state_change(o) { if o == left { ... } } }` [ÖRNEK: `examples/alex/features/story.uw:10-76`]; HUD çubuğu `every frame { ui.keep_alive(stamina_hud) }` + `screen stamina_hud { on run { ui.bar_update(...); ui.show(...) } }` [ÖRNEK: `examples/alex/features/stamina.uw:9-38`]; tüm bileşen galerisi `screen widget_gallery` [ÖRNEK: `examples/probes/ui_probe/main.uw:25-180`]; `std.ui` saf UW yardımcıları (`panel`, `bar`, `bar_update`, `show`, `keep_alive`) [ÖRNEK: `crates/uw_core/std/ui.uw:7-120`].
- **Dikkat:** Motor tek seferde **tek presentation** gösterir; UW'de HUD her karede `ui.keep_alive` ile kendini geri açar, başka ekran açıkken bekletilir [RAPOR: `docs/KNOWLEDGE.md:105-108`]. Lua da aynı motor sınırı yüzünden bekçi zamanlayıcı yazmak zorunda kalmış (`clock.lua:63-70`) — yani bu zayıflık Lua'ya özgü değil, motordan geliyor. Lua'nın `menu.lua`'sı gibi tablo güdümlü, satırları döngüyle dinamik üreten + kaydırma kaplı genel bir menü/liste yardımcısı UW `std.ui` için değerli bir ders (bkz. §6 LUA-1); buna karşılık UW'nin tipli `ui` tutamacı ve `screen` sözdizimi elle overlay/container uğraşını büyük ölçüde kaldırır.

### 3.6 Kayıt (save) ve kalıcı veri

- **Lua:** oyun kaydına ek payload için **yan dosya** kalıbı: `game.OnSave(slot)` → `game.str_store_savegame_md5(0, slot)` → `game.s0` MD5'i → `%savegames%/sg%02d.json` dosyasına `{md5, data}` JSON'u yazar (`savegame_mgr.lua:28-48`); `game.OnLoadSave(slot)` aynı yolu okur, `data.md5 == md5` değilse veriyi reddedip "md5 mismatch" loglar (`:50-72`). `settings.lua:20-95` her bölümü `settings/<ad>.json` dosyasında tutar; ayarlar kayıttan bağımsız, makine/oturum düzeyindedir. Dünya zamanlayıcıları `storage`/`trigger_date` alanlarıyla bu yana yazılır (`event_mgr.lua:297-323`).
- **Lua tarafındaki zaaflar [KOD OKUMASI]:**
  - `io.open(path, "w+")` doğrudan hedef dosyaya yazar; geçici dosya + ad değiştirme yok, yazma ortasında kesilirse JSON yarım kalır (`savegame_mgr.lua:34-41`, `settings.lua:25-30`);
  - MD5 uyuşmazlığında eski `savegame_mgr.data` temizlenmiyor (`:63-69` `else` yalnız loglar) — önceki oturumun verisi bellekte kalabilir;
  - şema sürümü/göç yoktur; alan eklenince eski JSON sessizce eksik veriyle çalışır;
  - `game.OnGameLoad = function() ... event_mgr.dispatch("OnGameLoad", slot, md5) end` (`:23-26`) içindeki `slot`/`md5` hiçbir yerde tanımlı değil (tüm korpusta tarandı) — Lua bunları `nil` olarak geçirir, derleyici uyarı vermez. Hot reload commit'inin "event error" dersi bu türdendir.
- **UW karşılığı (gerçek kod/tasarım):** kalıcı değişken `var`, `class`, liste ve akışlar `uwstore` sütunlarına gider; `slots.lock`/`variables.lock`/`flows.lock`/`native.lock` kilittir; kayıt etkisi her derlemede raporlanır, `KAYIT KIRAR` varken kurulum engellenir; `migrate to N` göç tasarımı [TASARIM:§11, §15]. Örnekler: `var agent.stamina = 100 in 0..100` [ÖRNEK: `stamina.uw:3`]; `var party.sty_banner_camp` yorumu "Saved with the game" [ÖRNEK: `examples/company/features/story.uw:54-56`]; `var log = ""` not defteri kayıtta kalır [ÖRNEK: `examples/alex/features/notes.uw:1-19`]; `std.settings.ModOption`: `class` üzerinde değer/aralık/adım/varsayılan, kayıt/yüklemede otomatik korunur [ÖRNEK: `crates/uw_core/std/settings.uw:1-29,82-100`].
- **Karar:** oyun içi kalıcı veride UW **daha kolay ve güvenli** (tip/ölçek/aralık + kilit + rapor). İki gerçek fark: (a) Lua `settings/*.json` **kayıt dışı, makine düzeyi** ayar; UW `std.settings` bir `class` olduğu için **kayıt başına** yaşar — birden çok kayıtta ortak ayar istenirse karşılığı yok (bkz. §6 LUA-5, açık karar); (b) Lua'nın MD5'li yan dosya **fikri** harici bir Save Guard/Studio denetimi için yararlı, ama atomik yazma + uyuşmazlıkta durumu sıfırlama + şema sürümü eklenmeden taklit edilmemeli (bkz. §6 LUA-4). Metin kalıcılığı UW'de gizli asker adıyla sınırlıdır; `str_equals` kitte olmadığı için metin karşılaştırması yalnız `== ""` düzeyindedir [RAPOR: `docs/KNOWLEDGE.md:39`, TASARIM:§4.3, B6].

### 3.7 Hata ayıklama, günlük ve konsol

- **Lua:** `print`, `game.server_add_message_to_log(str)` (`log`), `dbgp`/`dbge`/`lprint`/`logTable` yardımcıları [KLON: `singleplayer/native_demo_mod/lua/util.lua:290-337`]; `rgl_config.ini`'de `bSuppressScriptErrors`/`bSuppressWarnings`/`bLuaDisableGameConstWarnings` ayarları (`singleplayer/native_demo_mod/lua/readme.md:12-22`). `modules/console.lua` (271 satır) ekran içi REPL'dir: satırları `console_script.lua` dosyasına yazar/okur (`:4-25`), `loadstring(txt)` + `pcall(f)` ile **kullanıcının yazdığı Lua'yı çalışma zamanında derleyip koşturur** (`:27-43`).
- **UW karşılığı:** `display.message(...)`; `std.debug` sayaç + `assert_eq`/`assert_true` + `summary` (başarısızlıkta kırmızı mesaj) [ÖRNEK: `crates/uw_core/std/debug.uw:1-71`]; `uw build --debug` koşul/olay izlerini `dosya:satır` ile günlüğe basar, liste taşması/bayat tutamaç/sıfıra bölme izlenir; `uw log` `rgl_log.txt`'i UW kaynağına eşler; `uw explain <kod> --tr` [TASARIM:§17; RAPOR: `docs/KNOWLEDGE.md:43-50`]. UW'de `loadstring`/`eval` karşılığı yoktur ve güvenlik nedeniyle eklenmemelidir; Lua konsolunun sağladığı "canlı deney" ihtiyacı `--debug` izi + Studio'nun bunu göstermesiyle karşılanır (bkz. §6 LUA-2, LUA-8).

### 3.8 Kütüphane ve modül kullanımı

- **Lua:** `require` (45 çağrı, 28 hedef) `package.loaded` önbelleğiyle çalışır; `event_mgr`, `timeout`, `settings`, `savegame_mgr`, `root_menu` **global** obje olarak paylaşılır; `main.lua:18-21` yorumu bunun taşınabilirlikten ödün olduğunu kendisi söyler. `json.lua` gömülü (rxi MIT); `regex` (6 require), `lanes`, `lsqlite3`, `bit` depoda yok, WSE2 ortamından gelir [KLON: `require` sayımı; RAPOR:26,47]. `map_scripts.lua:1-67` harita adına göre `map_scripts/<ad>.lua` dosyasını `loadfile` + `setfenv` ile çalıştırır; `event_mgr.subscribe` sarmalanarak harita değişiminde abonelikler otomatik silinir (`:57-67`). `nw_prop_groups/main.lua:9-26` ise yeniden yükleme + `dofile("json.lua")` ile kendi mini çalışma zamanını kurar.
- **UW karşılığı:** `import` dosya=modül; `import std.<ad>` ile gelen **saf UW** standart kütüphane (`curve, debug, geo, list, math, rand, settings, text, time, ui` — 10 modül); kullanılmayan yardımcı derlemeye girmez; `_` özel ad, döngüsel import hata, aynı ad iki kez bağlanamaz [TASARIM:§9; ÖRNEK: `crates/uw_core/std/*.uw`, `examples/probes/tut_g2_e12/std_tut/main.uw:6-24`].
- **Karar:** Modül sınırı ve ad çakışması UW'de **daha kolay/güvenli**. Lua'nın kazandığı: JSON, SQLite, iş parçacığı (`lanes.linda`, `stats.lua:4-67`, `stats_worker.lua:1-100`), regex gibi **harici yetenekler** — bunlar zaten WSE2 Lua ortamına/capability'ye bağlıdır, UW v1 kapsamında değildir. `setfenv` sandbox değildir: fenv'in metatable'ı `_G`'ye düşer (`map_scripts.lua:9-33`), yani `io`/`loadfile` erişimi kapanmaz [KOD OKUMASI; RAPOR:50].

### 3.9 Çalışma zamanı ve hata modeli: Lua vs UW

| Konu | Lua (WSE2) [KLON] | UW v1 [TASARIM/ÖRNEK] |
|---|---|---|
| Tip denetimi | Yok; metin anahtarlı tablolar, `nil` çalışma zamanında patlar. `savegame_mgr.lua:25` tanımsız `slot`/`md5`; `game.const.triggers[bozuk_ad]` `nil` döner | `number/bool/text/pos`, kit türleri, `class`, `list[N]`, `fn(T)->U`; bilinmeyen tür/ad hata [§4] |
| Ölçek | Elle `game.reg`/preg/sreg, `call_script` sonrası ham değer; yorumlarla bilgi | Milli/Raw ayrımı, kit ölçek tablosu, sınır dönüşümü derleyicide [§4.2] |
| Olay bağlama | Metin kimlik + regex; yazım hatası çalışma zamanı; dinleyici sırası `pairs` | `on`/`every`/`after`/`wait`; türden çözüm, import sırası belirli [§10-11] |
| Bellek | Tablolar sınırsız, GC; küresel durum | `list[N]`, `class max N`, `uwstore` sütunu, statik yazmaç penceresi, taşma = derleme hatası [§4,§8,§16] |
| Kayıt | Ayrı JSON yan dosya + MD5; şema/göç/atomiklik yok | `uwstore` + kilit dosyaları + `KAYIT KIRAR` + `migrate to N` [§15] |
| Hata yönetimi | `pcall` (4), `assert` (6), `error(` (2); hata fırlatma | İstisna yok; `-> bool` ve `none`; `--debug` günlüğü; derleme diyagnozları [§17] |
| Geliştirme döngüsü | Anında hot reload (`hot_reload.lua:20-68`, Ctrl+Shift+O); yine de `do_actual_reload` `pcall`sız | `uw check`/LSP + kit derlemesi; tam `alex` build 38,8–40,6 s (kit %85–87) [RAPOR: DERLEME_SURESI.md] |
| Güvenlik | `io.open` (18), `loadstring/loadfile` (2), `dofile`, `setfenv`; ortam sandbox'sız [RAPOR:50] | Mod kodu derlenir, `eval`/dosya G/Ç yok; `ms { }` bile derlenen kit işlemidir; `_` dosya özel [§9,§18] |
| Test | Depoda test/CI yok; WSE2 + oyun elle | `uw_core` golden testleri, `uw_sim` (kapsamı gelişiyor), compile-time denetimler |

- **Lua'nın somut kalıp hatalarından iki örnek [KOD OKUMASI]:** (1) `root_menu.lua:10-22` menü sahibini metin `owner_name` ile `owner_data[owner_name]` tablosuna yazar; `clock.lua:76` ve `center_dot.lua:40` ikisi de `"Clock"` sahibini kullanır — ikincisi birincinin `owner_data` kaydını ezer. Şimdilik ikisinin de `OnChange`'i öğe üzerinde olduğu için görünür bir kırılma yok (`menu.lua:489-495`), ama ortak sahip `callbacks`'i eklenirse sessizce kaybolur; derleyici bunu göremezdi. (2) `root_menu.lua:25` düğme kimliğini `getFunctionId(callback)` ile üretir, fonksiyon değerinin adı/numarasına güvenir; UW'de ekran parçaları tipli `ui` tutamacıdır, kimlik çakışması derleme zamanında ad alanıyla yönetilir.
- **UW'nin de sınırları (dürüst):** `after`/`wait` süresi derleme zamanında görünür olmalı (`contracts.uw:16-18`); `wait`'i geçen metin/konum yerelleri v1'de yasak [TASARIM:§11]; metin karşılaştırma çok sınırlı (`str_equals` kitte yok) [KNOWLEDGE:39]; tek presentation yuvası (motorsal) [KNOWLEDGE:105-108]; çalışma zamanı dosya okuma/JSON yazma yok (§3.3); kayıt dışı makine ayarı yok (§3.6). Bunların bir kısmı motor sınırı, bir kısmı bilinçli güvenlik tercihi, bir kısmı da aday iyileştirme (§6).

## 4. Hangi kalıp neden kolay/zor (özet)

| Kalıp | UW'de daha kolay mı? | Gerekçe (tip/güvenlik, derleme, kayıt, performans, WSE2, lisans) |
|---|---|---|
| Tetik/olay bağlama, koşullu dinleyici | **Evet, çok** | `on`/`every`/`when` derleme zamanı tür/yer denetimi, deterministik sıra [§3.1]; Lua 340/155 satır çerçeve + metin anahtar + `pairs` sırası |
| Zamanlayıcı/akış (gecikme, iptal, kayıt) | **Evet** (kayıtta ve okunurlukta); **hayır** (çalışma zamanı süresi) | `wait`/`after`/`flow`/`flows.lock` hazır [§3.2]; `after` süresi derleme zamanı sabiti, Lua `timeout.add(runtime_ms)` serbest |
| Günlük oyuncu/parti/asker/eşya çağrıları | **Evet, çok** | tipli alıcılar, sonuç değerleri, ölçek/yazmaç derleyicinin [§3.4]; Lua `game.op`/reg/preg elle |
| Arayüz: ekran, menü, HUD | **Evet** (sıradan ekranlar) | `screen` + `std.ui` tipli `ui`; Lua 523 satır `menu.lua` + metatable hileleri [§3.5]; öte yanda tek presentation yuvası ve dinamik liste/kaydırma yardımcısı eksiği |
| Kayıt: kalıcı alan, liste, sınıf | **Evet, çok** | `uwstore` + kilit + `KAYIT KIRAR` + `migrate`; Lua JSON elle, atomik değil, şema yok [§3.6] |
| Kayıt dışı (profil/makine) ayar | **Hayır** | Lua `settings/*.json`; UW `std.settings` kayıt başına `class` [§3.6] |
| Veri tablosu: sabit/küçük | **Evet** | `const`, `list[N]`, `class max N`, `for ... where`; kilitli sütunlar [§3.3] |
| Veri: dosyadan/JSON'dan dinamik yükleme | **Hayır** | UW'de çalışma zamanı dosya G/Ç/JSON yok; çözüm derleme zamanı üretilmiş `.uw` (`map_zones.uw`) |
| Kütüphane/modül ve ad çakışması | **Evet** | `import` grafiği, `_` özel, döngü hatası, ölü yardımcı atma [§3.8]; Lua global singleton + `package.loaded` |
| Harici kütüphaneler (SQLite, lanes, regex) | **Hayır (kapsam dışı)** | WSE2 Lua ortamına özgü; UW v1 tek oyunculu Native [VISION:85] |
| Hata ayıklama: anlık deneme | **Hayır** (Lua daha hızlı) | Lua hot reload; UW build ~39-41 s (kit ağırlıklı) [DERLEME_SURESI]; güvenli karşılık `--debug` + `uw log` |
| Hata yakalama: yazım/tip/ölçek | **Evet, çok** | Derleme zamanı; Lua'da 4 `pcall`/6 `assert`, tip hatası çalışma zamanı [§3.9] |
| Performans (oyun içi) | **Muhtemelen UW lehine; ölçülmedi** | Lua yorumlayıcı + her kare `timer_0` içinde tablo dolaşma/yoklama; UW doğrudan kit işlemlerine derlenir [KOD OKUMASI; RAPOR: `luaGuide` motor çağrılarının biraz yavaş olduğunu not eder, :119]. Bu turda kıyas ölçümü yapılmadı |
| WSE2 zorunluluğu | **UW lehine** | Tüm Lua örnekleri WSE2 ister (`readme.md:7-10`); UW v1 düz Warband 1.174 [VISION:85; WSE2.md:15] |
| Lisans | Beraber; dikkat şart | Kumpuu MIT (atıfla kullanılabilir), `json.lua` rxi MIT, `msfiles/header_*.py` belirsiz (kullanılamaz); UW'de alınan kod yok |

## 5. Lua örnekleri ne yapıyor (kısa envanter)

| Alan / dosya (satır) | İçerik | UW karşılığı |
|---|---|---|
| `lua/main.lua:1-29` | `game.op.make_default()`, `require` sırası: hot_reload, util, event_mgr, timeout, settings, savegame_mgr, root_menu, 6 modül | `import` grafiği; `main.uw` girişi [TASARIM:§9] |
| `lua/event_mgr.lua:1-340` | Tetik eşleme, tuş kombinasyonları, meta/ağ filtresi, dünya zamanlayıcıları, save kancaları | `on`/`every`/`after`/`when`, `flows.lock` [§3.1-3.2] |
| `lua/hot_reload.lua:1-69` | Ctrl+Shift+O; `pcall(before_hot_reload)`; `package.loaded` temizliği; `dofile("main.lua")` | Derleme yeniden (`uw build`); `before_hot_reload` kavramı yok; Studio Oyna/iz §6 LUA-2 |
| `lua/timeout.lua:1-65` | Görev saati kuyruğu (`add/next_frame/add_script/cancel`), görev başında sıfırlama | `wait`/`after`/`flow.cancel()`; `std.time` [§3.2] |
| `lua/settings.lua:1-110` | Metatable'lı bölümler, JSON yükle/kaydet, 5 sn debounce | `std.settings.ModOption` (kayıt başına); makine ayarı boşluğu §6 LUA-5 |
| `lua/savegame_mgr.lua:1-73` | MD5'li `sg%02d.json` yan dosyası, `OnSave/OnLoadSave/OnGameLoad` | `uwstore` + kilitler + `migrate`; MD5 fikri Save Guard aracına §6 LUA-4 |
| `lua/root_menu.lua:1-88`, `lua/menu.lua:1-523` | J ile açılan ortak menü; tablodan overlay üretimi, scroll container, metatable proxy | `screen` + `std.ui`; birleşik `menu` kayıtları [TASARIM:§12.1]; §6 LUA-1 |
| `lua/modules/console.lua:1-271` | Ekran içi Lua konsolu, `loadstring`, `console_script.lua` dosyası, `hookOperation` | Yok (bilinçli); `--debug` + `uw log`; §6 LUA-2 |
| `lua/modules/clock.lua:1-98`, `center_dot.lua:1-52` | `game.addPrsnt` + bekçi zamanlayıcı + root_menu seçeneği | `screen` + `ui.keep_alive`; tek presentation sınırı [KNOWLEDGE:105-108] |
| `lua/modules/battle_toys.lua:1-297` | 30 fps fizik, vektör çarpışma, `timer_0.1` aboneliği, settings | `every frame`/`every 0.5 seconds` + `pos` işlemleri (parça parça; ağır vektör işlemleri v1'inde yok) |
| `lua/modules/scene_tools.lua:1-451`, `height_map.lua:1-218`, `bmp.lua:416` | Uçuş kamerası, teleport, BMP yükseklik okuma, kontur | Editor/Studio tarafı daha uygun; çalışma zamanı dosya okuma UW'de yok |
| `lua/modules/world_map.lua:1-53` | Saatlik hatırlatıcı (`world_timer(1, ...)`) + `world_key_r` sessizleştirme + `game_event_party_encounter` | `every 1 hour` + `var` + harita menüsü seçeneği (haritada tuş olayı yok); §6 LUA-3 |
| `multiplayer/lua/*` (`main.lua:1-10`, `event_mgr.lua:1-155`, `stats.lua:1-308`, `stats_worker.lua:1-238`, `map_scripts.lua:1-67`, `prop_group_mgr.lua:1-192`, `frigate.lua:1-74`, `util.lua:1-309`) | Dedicated NW: `lanes` worker + `lsqlite3` istatistik, harita betiği yükleme/otomatik unsubscribe, JSON prop grupları, top grupları | Çok oyunculu v1 kapsamı dışı [VISION:88]; `setfenv`/otomatik unsubscribe fikri `when`/akış iptaliyle; SQLite/worker karşılığı yok |
| `singleplayer/nw_prop_groups/lua/main.lua:1-121` | Edit Mode'da seçilen prop'ları JSON grup olarak kaydetme, hot reload | Studio Harita/Sahne Atölyesi işi (Map Editor `map_zones.uw` üretimi gibi) |

**Not:** `prop_colors.lua` (1.095 satır) yorumunda bir LLM tarafından üretildiğini söyler (`:1-2`); kalite homojen değil [RAPOR:51]. Bu belgede hiçbir Lua kodu kopyalanmadı.

## 6. UW dili için somut dersler / aday öneriler (ROADMAP değiştirilmedi)

> Hepsi **Perspektif Anayasası'na** uygun: mekaniğe özgü kelime yok; yalnız genel yapı taşı, `std` kütüphanesi veya araç/Studio adayı. "Başla" demek değil; karar Claude/meclisindir. Öncelikler öneridir.

| # | Aday | Dayanak | Neden dil kelimesi değil / turnusol | Öneri öncelik |
|---|---|---|---|---|
| LUA-1 | **`std.ui`: tablo güdümlü liste/satır + kaydırma kabı yardımcısı** (satırları `list[N] of ui` ya da `const` şablondan kuran, container/area_size/konum aralığını tek yerde yöneten saf UW fonksiyonları) | `menu.lua:117-200` elle scroll container + satır ölçüleri; `examples/company/features/hud.uw:160-200,367-394` ve `examples/probes/ui_probe/main.uw:124-136` her ekranda aynı işi tekrar yazıyor; `std/ui.uw:1-120` zaten saf UW | `std` fonksiyonu; derleyici kelimesi gerekmez. Mevcut `ui`, `list`, `screen` yeterli; yalnız tekrar eden yerleşim hesabı yardımcıya iner | P2 (std sadeliği) |
| LUA-2 | **Güvenli geliştirme döngüsü: `--debug` izini Studio'da gösteren "canlı iz/watch" paneli + `uw log` kaynak eşlemesi** (Lua hot reload + konsolun güvenli karşılığı; `eval`/`loadstring` yok) | `hot_reload.lua:34-68` anında reload; `console.lua:27-60` canlı deney; UW'de build 38,8-40,6 s [DERLEME_SURESI]; `--debug` zaten tasarımda [DIL_V1:§17] | Dil değişikliği değil; mevcut diyagnostik/derleme izi verisinin görüntülenmesi. Yeni kelime yok | P2 (Studio/araç) |
| LUA-3 | **Akış/zamanlayıcı süresinin çalışma zamanı ifadesi olabilmesi** (`after expr { }` / `wait expr` ya da genel `std.time` "şu anda + D kadar sonra tetikle" akış yardımcısı); `contracts.uw:16-18` ve `world.uw:249-258` sabit süre zorunluluğunu kaldırır | Lua `timeout.add(time_ms, cb)` çalışma zamanı süresi alır (`timeout.lua:31-42`); UW `after` yorumu "compiler can see at build time" [contracts.uw:16-18] | Yeni mekanik kelimesi değil, var olan `after`/`wait` süre alanının genelleşmesi; meclis + P0 turnusol ister. Alternatif: `std` içinde `every` yoklamalı yardımcı (derleyici değişmez) | P2 (önce std, gerekirse meclis) |
| LUA-4 | **Save Guard için MD5/sürüm yan dosyası fikri** (uygulama aracı/Rust; dil değil): `{schema, md5, data}`; **atomik yaz (geçici + rename)**, MD5 uyuşmazsa veriyi reddet **ve bellekteki eski durumu sıfırla**, sürüm alanıyla şema denetimi | `savegame_mgr.lua:28-72` yan dosya + MD5; zaafları §3.6; `docs/bilgi/SAV_BICIMI.md` ve S30 hattı | Mod dilinin kayıt sözleşmesi zaten kilitli; bu bir test/denetim aracı fikri. MIT fikir atıfla; kod alınırsa kumpuu (ve rxi `json.lua` uyarlanırsa) atfı `THIRD_PARTY_NOTICES.md`'ye | P2 (S30/Save Guard) |
| LUA-5 | **Kayıt dışı (profil/makine düzeyi) ayar kararı:** `std.settings` kayıt başına `class`; Lua `settings/*.json` kayıttan bağımsız. Ortak ayar gerekiyorsa Studio/launcher ayarı mı, yoksa ayrı bir "global ayar" yeteneği mi (dosya G/Ç'si olmadan) — açık karar | `settings.lua:20-95`; `std/settings.uw:1-3` ("survive save/load") + `class` kayıt semantiği [DIL_V1:§15] | Yeni kelime değil, ürün/araç kararı; v1 dilini büyütmeden mevcut `std.settings`'in sınırı belgelenmeli | P2 (karar sorusu) |
| LUA-6 | **Veri güdümlü içerik için derleme zamanı üretici:** Studio'nun `map_zones.uw` gibi `.uw` üretmesini genelleştir (JSON/prop grubu → `const`/`list`/`class` + `fn`); çalışma zamanı JSON okuyucu eklenmez | `prop_group_mgr.lua:1-55`, `nw_prop_groups/main.lua:73-125` JSON veri kalıbı; `examples/alex/lib/map_zones.uw:1-36` zaten üretim kalıbı | Araç düzeyi üretici; dile `json` kelimesi girmez, çıktı sıradan UW olur; kilit/kayıt güvenliği korunur | P2 (Studio) |
| LUA-7 | **Olay dinleyici sırası ve tekrar için golden/`uw_sim` kanıtı:** aynı olaya çok dinleyici import sırasıyla mı çalışıyor? Lua'daki `pairs` sırasızlığına karşı UW'nin sözü [DIL_V1:§10] testle sabitlensin | `event_mgr.lua:241-247`; DIL_V1 §10 "eşzamanlı, import sırasıyla" | Yeni kelime değil; mevcut tasarımın doğrulama boşluğu. Golden/sim testi | P2 (test) |
| LUA-8 | **WSE2 Lua köprüsü ileride açılırsa güvenlik sınırı:** mod betiğine `io`/`loadfile`/`os`/`loadstring` verilmez; dosya G/Ç ve ağ ayrı, açık yetenek (capability) olarak istenir; güvenilmeyen betik çalıştırılmaz | `console.lua:34`, `settings.lua:25`, `savegame_mgr.lua:34`, `map_scripts.lua:47-53`; [RAPOR:50] | Dil kelimesi değil; M01'in Lua kapsam dışı notu [WSE2.md:121,158] için güvenlik ilkesi | P2 (WSE2 Lua açılırsa) |

## 7. Port edilebilecek 1–3 küçük örnek fikri (lisans uygun, kod kopyalanmadan)

> Lisans: fikirler kumpuu MIT korpusundan ilhamla; **Lua kodu kopyalanmaz, UW kendimiz yazarız**. Aşağıdaki UW parçaları **taslaktır, bu turda derlenmedi/test edilmedi**; sözdizimi mevcut `examples/` kalıplarındandır (DIL_V1 göçü ayrı iş).

1. **Saatlik dünya haritası hatırlatıcısı + harita menüsünden sessizleştirme** (`world_map.lua:1-45` fikri; WSE2 `world_key_r` yerine Native'in harita menüsü — haritada tuş olayı yok, `world_map` yorumu ve `hud.uw:20-21`). UW taslağı:

```uw
import std.time
var servant_silent = 0
every 1 hour {
    if servant_silent == 0 {
        let hour = time.hour_of_day()
        display.message("It is now {hour} o'clock.")
    }
}
extend menu.camp {
    option servant_quiet "Silence the hourly reminder" {
        servant_silent = 1 - servant_silent
    }
}
```

2. **Kayıtta kalan ayar anahtarı (toggle/slider) + ekran** (`settings.lua:20-95` fikri; UW'de `std.settings` + `class` — kayıt başına çalışır, §3.6). UW taslağı (gerçek kullanım `examples/parite_3/features/morale.uw:3-4,51-58`'de var):

```uw
import std.settings
var blip_opt: ModOption
fn toggle_blip() {
    if blip_opt == none { blip_opt = settings.make_toggle(true) }
    blip_opt.toggle()
    display.message("Blip: {blip_opt.get()}")
}
```

3. **Kayıt bütünlüğü yan dosyası deneyi (dil değil araç):** `savegame_mgr.lua:28-72`'deki `{md5, data}` fikrinin güvenli hâli — Rust/Studio tarafında geçici dosyaya yazıp atomik ad değiştirme, uyuşmazlıkta veriyi reddetme **ve** eski yüklenmiş durumu sıfırlama, `schema` alanıyla sürüm denetimi. Dilin kayıt sözleşmesini değiştirmez; S30/SAV_BICIMI test aracı için küçük bir deney olur. Kod bu turda yazılmadı.

## 8. Açık kalanlar / doğrulanamayanlar

- Hiçbir Lua örneği çalıştırılmadı (WSE2 + Warband + NW/Native modülü gerekir); Lua tarafındaki tüm davranış iddiaları klon kodu ve depo raporuna dayanır; `game.*` API'sinin güncel WSE2'de birebir çalıştığı doğrulanmadı [RAPOR:26,47-49].
- `[KOD OKUMASI]` işaretli bulgular (`savegame_mgr.lua:25` nil argüman, `settings.lua` debounce'un `timeout.lua:64` ile silinmesi, `root_menu` "Clock" çakışması, MD5 uyuşmazlığında eski veri) oyunda sınanmadı; bunlar bu belgenin önerisini değil, yalnız dil karşılaştırmasını besler.
- UW performans kıyası (Lua yorumlayıcı vs derlenmiş kit işlemleri) ölçülmedi; "UW lehine olabilir" yalnız yapısal çıkarımdır.
- §6'daki 8 aday ROADMAP'e eklenmedi; öncelik/sıra kararı Claude ve meclisindir. LUA-3 meclis onayı olmadan dil değişikliği sayılmaz; LUA-1/LUA-5/LUA-6 önce tasarım/karar ister.
- `THIRD_PARTY_NOTICES.md` depoda bulunmadı ve bu turda hiçbir üçüncü taraf kodu alınmadığı için oluşturulmadı.
- `docs/acikkaynakarastirma/repolar/` içindeki genel Lua araç raporları (`lua-language-server`, `stylua`, `luanti`) Warband Lua'sıyla ilgili değil; yalnız depotaki `warband-lua-examples.md`, `wse.md`, `wse2-releases.md` ve `ozet_motor_sim.md` bağlamı kullanıldı.

## 9. Kaynaklar

- **Klon:** `_yerel/acikkaynakarastirma/repolar/warband-lua-examples/` (`1d44b91`): `singleplayer/native_demo_mod/lua/{main,event_mgr,hot_reload,timeout,settings,savegame_mgr,root_menu,menu,util}.lua`, `modules/{clock,center_dot,console,world_map,battle_toys,scene_tools,height_map}.lua`, `readme.md`, `LICENSE`; `multiplayer/lua/{main,event_mgr,timeout,map_scripts,stats,stats_worker,prop_group_mgr,frigate,util}.lua`, `map_scripts/scn_mp_custom_map_55.lua`; `singleplayer/nw_prop_groups/lua/main.lua`; sayımlar bu turda geçici bir Python betiğiyle yapıldı (depoya yazılmadı).
- **Depo raporları/özetler:** `docs/acikkaynakarastirma/repolar/warband-lua-examples.md`; `docs/bilgi/WSE2.md`; `docs/acikkaynakarastirma/ozet_motor_sim.md:15,40,79,119,147`; `ozet_derleyici.md:56-62,117-124`; `repolar/wse.md:23,33-34,45`; `repolar/wse2-releases.md:16-24,33,46`.
- **Bizim belge/kod:** `docs/VISION.md:85,128-156`; `docs/meclis/v2/DIL_V1.md` (§0, §4-§11, §15-§18, §22); `docs/KNOWLEDGE.md:7-9,39,43-50,105-110,115-126`; `docs/bilgi/DERLEME_SURESI.md:1-20`; `docs/bilgi/SAV_BICIMI.md`; `docs/HARITA.md`; `examples/alex/main.uw`, `features/{story,stamina,sprint,sort,notes}.uw`, `lib/map_zones.uw`; `examples/company/features/{hud,story,world,contracts,economy,camp,battle,core/company}.uw`; `examples/farewell/features/farewell.uw`; `examples/parite_3/features/morale.uw`; `examples/parite_1/features/deny_terms.uw`; `examples/probes/{ui_probe,wait_probe,record_triggers,tut_g2_e12/class_tut,tut_g2_e12/std_tut}/main.uw` (ve `features/simple_events.uw`); `crates/uw_core/std/{ui,time,settings,debug}.uw`.
- **URL'ler:** <https://github.com/kumpuu/Warband-Lua-Examples> · <https://github.com/kumpuu/Warband-Lua-Examples/blob/master/LICENSE> · <https://github.com/Ruslan-700/WSE2-Releases>.
