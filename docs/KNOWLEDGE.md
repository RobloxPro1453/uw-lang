# Bilgi birikimi

Koddan bakarak görülemeyen şeyler: tuzaklar, denenip bırakılan yollar, ortamın tuhaflıkları. Koddan okunabilen şey buraya yazılmaz. Her madde 1-3 satır; yanlış çıkan bilgi o an düzeltilir.

## Tuzaklar

- **[DENEY] Yeni dil oyunda çalışıyor (sahibi, 2026-11-22):** `examples/alex` ile dayanıklılık çubuğu sol altta göründü, boyu
  doğru; Alt ile koşma hızlanıyor, çubuk azalıp doluyor. Yani tek HUD sunumu, kare dağıtıcısı, ajan alanı (slot),
  `ti_on_agent_spawn` başlangıç değeri, `per second` oranı ve `agent_set_speed_modifier` oyuncuda çalışıyor; ekran
  0..1000 × 0..750 ve `mesh_white_plane` ×50 ölçüsü doğru.
- **`neq`, `lt`, `le` işlem değil:** kitte `neg|eq`, `neg|ge`, `neg|gt` takma adı (header_operations.py:444-446), atlas'ta yoklar; `uw_core` `emit` bunları kendisi çevirir. Satır içi test atlasına bunları işlem diye koymak hatayı gizler. (2026-11-22)
- **HUD ölçüleri (`[KİT]` + `[DENEY]`):** presentation ekranı x 0..1000, y 0..750 (tepe 750); `mesh_white_plane` boyutu ekran birimi başına 50 (Native çok oyunculu skor tablosu: 16500 → 330 birim, `module_presentations.py` ~6589; 2026-11-22 Alex denemesinde doğrulandı).
- **Kit tuple ile listeyi ayırır:** Native değerleri JSON'a "her şey dizi" diye dökülüp geri basılınca 7 `process_*` adımı düşer (`"%f" % [..]`, `%d` liste alır). Atlas bu yüzden tuple = JSON dizisi, liste = `{"list": [...]}` tutar; UW yazıcısı da bu ayrımı korumalı. (D3, 2026-11-15)
- **ID adında ` = ` olabilir:** 17 Native string'in kimliği ` = ` içeriyor (`str_giver_troop_=_s2 = 2567`); Python bunu zincirleme atama okur. `ID_*.py` satırı son ` = `'den bölünür; düzenli ifadeyle ad aramak yanlış sonuç verir. (atlas, 2026-11-15)
- **ID dosyası adı küçültmeyebilir:** `ID_scene_props.py`'de `spr_Shield` gibi büyük harfli kimlik var; ad karşılaştırması kitin `process_common.convert_to_identifier` işleviyle ve büyük/küçük harf duyarsız yapılır. (atlas, 2026-11-15)

- **Aynı adlı iki kayıt: kod ilkini, ID dosyası sonuncusunu seçer.** İşlem içindeki `"itm_x"` metni `header_common.find_object` ile **ilk** eşleşmeye çözülür; Python adı `itm_x` (`ID_*.py`) ise **son** kayda. Native'de `itm_tutorial_arrows` kodda #1'i (indeks 4), ID'de #2'yi (133) gösterir. UW `ad#n` ve `uw explain` buna göre ("unreachable" uyarısı). (tur 2, 2026-11-15)
- **Oyunda `display_message` metninde `_` boşluk görünür ve mesaj kaybolur:** `--debug`'ın `uw: menu_x` yazısı oyunda "menu x" diye çıktı (sahibi, 2026-11-15). Kimlik gösterirken `_` yerine başka ayırıcı, kalıcı görünüm için log penceresi gerekir. (DENEY, debug derlemesi)
- **Diyalog kimliği tekil değil:** kit `dlga_<giriş>:<çıkış>` kimliğini aynı çift + aynı metinde yeniden kullanır (`create_auto_id2`); Native'de 2773 satır, 2762 kimlik. Kimlikler `conversation.txt`'den okunur, yeniden hesaplanmaz. (2026-11-15)
- **Kod etiketi ≠ ID öneki:** işlemlerde menü `mnu_`, görev şablonu `mt_` (ID dosyalarında `menu_`, `mst_`). Tablo kitin `process_operations.get_id_value`'sundan atlasa `ref_tag` olarak okunur; elle yazılmaz. (tur 2)
- **Hızlı metin (`"@..."`) eklemek çıktıyı yayar:** kit `quick_strings.txt` numarasını kit adım sırasında ilk kullanıma göre verir; scripts'e tek mesaj eklemek sonra işlenen menü/diyalog/trigger/şablon dosyalarındaki bütün hızlı metin numaralarını kaydırır (D4'te 7 dosya değişti). Zararsız ama "yalnız fark" önizlemesi ve `.txt` karşılaştırması için UW kendi metinlerini `str_` olarak sona eklemeli. (D4 yapımı, 2026-11-15)
- **Boş hızlı metin (`"@"`) kitin numaralarını kaydırır (2026-11-28, telefon deneyi, derlenmiş dosyadan kanıtlı):** kit onu `qstr_ ` diye metinsiz satır yazar; sonraki `process_*` adımının yükleyicisi (`load_quick_strings`, yalnız iki parçalı satırı alır) satırı atar, o adımdan sonraki hızlı metinler bir numara geri kayar, önceki adımın derlediği dosya (presentations) eski numaralarla kalır: her yazı komşusunun metnini gösterir. UW boş metni `str_clear` ile boşaltılmış yazmaç yapar (`lower::emit`).
- **Hızlı metin ve global değişken sırası derlemeler arasında korunur (2026-11-28):** kit `process_init` her derlemede `quick_strings.txt`'i siler ve numaraları ilk kullanım sırasıyla verir; global değişkenler de (Native tohumundan sonra) kullanım sırasıyla. Kayıt dosyası global değerleri numarayla saklar [kit-kanıtlı: `variables.txt` tohumu bunun için]; hızlı metinlerin saklanıp saklanmadığı [DENEY]. `uw build` son sırayı `quick_strings.lock`/`variables.lock`'ta tutar, tohumlar, yalnız sona ekler (`uw_kitrun::Kept`).
- **Metin değişkeni = gizli birliğin adı (2026-11-28):** Warband'da kalıcı metin yalnız nesne adlarıdır; `var t: text` için UW `trp_uwtext_<dosya>_<ad>` birliğini troops listesinin sonuna ekler. Sona eklenen bütün kayıtlar (yeni `new` kayıtlar dahil) tablo başına tek sayaçla `slots.lock` > `[new_<tablo>]`'da sıralanır (2026-11-29; ilk sürüm `[text]` ayrı sayaçtı, `new` kaydı eklenince sıra kayardı). Kitte iki metni karşılaştıran işlem yok (`str_equals` 1.171'de yok): yalnız `== ""` (`str_is_empty`).
- **`this_or_next|A` yalnız bir sonraki işlemle VEYA'lanır (2026-11-29, Qwen denetimi):** `this_or_next|A, B, C` = (A veya B) ve C; arada `store_*` olursa (hep tutar) grup hep geçer. Çekirdek `cond_or` iki tarafı ancak sağ taraf saf koşul zinciriyse birleştirir (eski ön yüz `uw_lower::is_pure_or` aynı kuralı biliyordu). `then` içinde başarısız işlem de `else_try`'a düşer: `else` varsa `then` kendi `try`'ına sarılır. `try_for_*` gövdesinde başarısız koşul yalnız o turu atlar, döngüyü kırmaz: `for … where` gövdesine `try` gerekmez.
- **Kanca yorumları güvenilmez:** 10 Native `game_*` script'i yorumda "Output: reg0" der ama gövdede `set_trigger_result` çağırır. `kit-meta/hooks.toml` ikisini ayrı tutar; kanal kesinliği oyun deneyiyle. (tur 2)

- **`rgl_log.txt` betik hatası biçimi (`uw log`, 2026-12-05; [KORPUS], oyunda DOĞRULANMADI):** açık kaynak modların kendi notlarında
  alıntılanan gerçek kayıt satırları: `At script: equip_best_melee_weapon. SCRIPT ERROR ON OPCODE 23: Invalid Script Parameter ID: 2; LINE NO: 2:`
  ve `At script: restore_hitpoints. … SCRIPT WARNING ON OPCODE 406: Invalid Player ID: 0; LINE NO: 1:` (`warband-opensource-mods`
  07-brytenwalda `module_mission_templates.py:1225`, `module_scripts.py:55530`). Betik adı `script_` öneki olmadan yazılır. Brytenwalda notu `At script:` kaydının hata satırının
  **ardından** geldiğini gösteriyor (ilk hatanın önünde kayıt yok); `uw log` bir hatadan sonraki kayıtları o hataya bağlar. İç içe
  çağrıda birden çok `At script:` dizilir (sırası doğrulanmadı; `uw log` hepsini dener, opcode'u tutan betiği alır). `LINE NO` betikteki işlem sırasıdır ama
  0'dan mı 1'den mi saydığı kanıtlarda çelişiyor (restore_hitpoints → 0'dan, equip_best_melee_weapon → 1'den); `uw log` iki yeri de dener,
  yalnız opcode'u tutanı alır. `rgl_log.txt` Warband klasöründe, her açılışta yeniden yazılır varsayılıyor (doğrulanmadı). Kanıt: A1.4 `log_probe` (CHECKUP).

## Motorun kitte olmayan kancaları — [DENEY 2026-12-06] (sahibi, `examples/probes/hook_probe`)
- 1.174 motoru, kitte (1.171) olmayan betikleri adıyla arıyor (`rgl_log.txt`: `UNABLE TO MAP GAME SCRIPT CODE`); UW bu adla betik yazınca motor **çağırıyor**.
- Çağrıldığı görülen: `game_character_screen_requested` (haritada C), `game_missile_launch` (ok atınca). Görülmeyen: `game_troop_upgrades_button_clicked` (parti ekranında yükselt düğmesi). Denenmedi: suya düşme, parti görüş, parti hızı.
- **Cevap kanalı kanıtlandı:** `game_character_screen_requested` içinde `set_trigger_result 1` → motorun karakter ekranı açılmıyor; `0` → açılıyor. UW: `on game.character_screen_requested { game.trigger_result = 1 }` ekranı kendi ekranımızla değiştirmenin yolu. **[DENEY start_probe]** Yaratmasız başlangıçta (menü 0 → harita) C hep engellenirse yaratma geri gelmiyor; kancanın içinden `change_screen_view_character` ekran AÇMIYOR; kanca 0 dönerse yaratma zinciri baştan başlıyor. Kancadan `jump_to_menu` ÇALIŞIYOR (kendi menümüz açıldı). Menü seçeneğinden `change_screen_view_character` (C hep engelliyken): hiçbir şey olmadı, sonra menü seçenekleri tepkisiz kaldı (oyun donmadı). Deneme 3: kancaya "geç" işareti verildi, kanca hiç sorulmadı, yine takıldı → `change_screen_view_character` menüden çağrılınca (yaratmasız başlangıçta) motoru bekletiyor; Native onu yalnız diyalogda kullanır. Deneme 4 ÇALIŞTI: C engellenip kendi `screen` açılınca statlar (STR 7 AGI 7 INT 5 CHA 6, altın, XP) doğru, Esc kapatıyor, C yeniden açıyor; yaratma hiç gelmiyor. **Karakter yaratmasız başlangıç = menü 0 → harita + C kancası 1 + kendi ekran** (`examples/probes/start_probe`). Kayıt: `kit-meta/engine_hooks.toml` > `played`.

## `override` — [DENEY 2026-12-06] (sahibi, `examples/probes/override_probe`)
- `override script.game_get_troop_wage(troop, party) -> number` çalışıyor: asker 1, kahraman 0, haftalık toplam doğru. Native'in toplam betiği cevabı `reg0`'dan okur → cevap `reg0`'a da yazılmalı (yazılıyor).
- `{ …; native(); … }` sarma: karşılaşma menüsünde önce/sonra satırları çıktı, Native davranışı (menü, diyalog) aynı.

## Eski bulguların özü (ayrıntı: docs/arsiv/knowledge-2026-11.md)

- **Faz 0 (D1-D3, 2026-11-15):** kit staging kopyasında 29 adım ~27 s hatasız ve bayt bayt tekrarlanabilir; `ID_*.py`'siz kopya çalışmaz (bootstrap şart). Atlas: 1060 op, 49 `game_*`, 27 tablo, 12815 kayıt. 29 modül sarmalayıcıyla ve 27 tablo atlastan yeniden basılınca 32 çıktı bayt bayt eşit.
- **Meclis bulguları (2026-11-15, kitle doğrulandı):** `ID_*.py` bayat olabilir (UW önyazar); çift adlı kayıtlarda (15 item, 31 string) `ad#n` zorunlu; `game_start` oyuncuyu rastgele eğitim alanına taşır; paylaşılan trigger nesneleri derin kopya ister; kit her adımı ayrı süreçte koşar (`-B` var olan `.pyc`'yi silmez); LLM raporları yalnız kitle doğrulanınca kanıt.
- **Decompile kalanı:** satırların %7,3'ü ham Native biçimi (koşul gövde ortasında); Native işlem bloklarında kit-kabullü tuhaflıklar (tek elemanlı demet, liste biçimli satırlar) var.


- [KİT] Şehir/kale/köy kayıtları kitte `fac_neutral` ile yazılır (ör. `module_parties.py:82` Praven); gerçek sahibi oyun başında `script_give_center_to_faction_aux` verir (`module_scripts.py:491`: Praven → `fac_kingdom_1`). UW kayıtta `faction neutral` görmek doğru ama yanıltıcı (ROADMAP P5).

- [DENEY 2026-11-22, sahibi] Alex koşusu kitin kelimeleriyle (`player.agent.speed > 0.5`, `agent.speed_modifier`,
  `mission.time + 2 seconds`) oyunda doğru: dururken Alt çubuğu azaltmıyor, yürürken hızlanıyor, çubuk bitince ~2 sn
  koşulamıyor. Kanıtlanan motor davranışı: `agent_get_speed` dururken ~0 verir; `get_distance_between_positions`
  (sıfır noktasından) hız büyüklüğünü verir; `set_fixed_point_multiplier 1000` Native'i bozmadı.

## Oyun deneyi turu — [DENEY 2026-11-29b] (sahibi, `alex`, yeni oyun)

- **Çalıştı (8):** telefon (Numpad 1), not defteri (Numpad 2, kaydet-yükle sürüyor), Excel tablosu (U, kaydet-yükle),
  sıralama (J), envanter penceresi (R), ekran X/Esc (açık ekranda Esc yalnız ekranı kapatır), yeni asker (5 River Guard,
  yükseltince Swadia milisine), kamp mantığı (gece sayısı, 8 saat dinlenme).
- **Kısmen (4):** kamp görseli (harita simgesi kampa dönmedi) · sinematik (kamera çalıştı; yazı çıkmadı; tekrar basınca baştan
  başlıyor; oyuncu kamerada hareket edebiliyor) · konuşma kutusu (`game_party_window` tableau'su yüz yerine tüm gövde, konum
  kaymış; düğmeler çalışıyor) · dost selamı (koşul doğru, ama metin Native'in evlilik/ziyafet satırı) · hesap makinesi
  (çalışıyor, görünüş kötü, ara sıra takılıyor).
- **Çalışmadı (1):** ağaç kesme (ağaç devrik doğuyor, can çubuğu yok).
- **Başlangıç:** stat/ad ekranı ve yüz editörü yine çıkıyor; ad ve yüz sonra `const` değerleriyle eziliyor; C ekranında ad
  değiştirilebiliyor. Yorumlar ve hipotezler: ROADMAP A8.1–A8.7.

## Oyun deneyi turu — [DENEY 2026-11-29e] (sahibi, `alex` 73d563b, 4. tur; sayfa `docs/arsiv/checkup-2026-11.md` sonu)
- **HUD yazısı görünüyor [DENEY]:** "Chapter I" bildirimsel HUD `ui.text` olarak (renk `16777215`, `visible = playing == 1`) çıktı ve
  çekim bitince kayboldu. Aynı metin modcu ekranında (`screen`, renksiz) üç turdur çıkmıyordu: fark ekran yolunda (renk/sunum).
- **Gizlilik durum yazısı [DENEY]:** dört `ui.text` + `visible` çalışıyor; şehirde HIDDEN, savaşta EXPOSED, saklanınca SEARCHING.
- **Vuruş mesajı [DENEY]:** `trigger.param_2` hasarı veriyor; son vuruşta can eksiye iniyor (motor eksi değeri tutuyor), ağaç devriliyor.
- **Portre:** `troop_note_mesh` boyutu 0.35'te de çok küçük; iki satıra bölünen yazı panelin içinde (`^` satır sonu çalışıyor).
- **Kamp:** "Rests taken" sayacı doğru, ama etkileşimli dinlenme `$auto_menu` varken 8 saat dolmadan (~1 saatte) menüye döndü.
  Native aynı çifti kullanır (`module_game_menus.py:8138-8139` `rest_for_hours_interactive` + `$auto_menu`); tetik her karede
  `map_free` ile bakar (`module_simple_triggers.py:99-128`). Erken dönüşün nedeni bilinmiyor.
- **Sinematik:** HUD (HIDDEN, stamina çubuğu) çekim boyunca ekranda kaldı; Alt ile stamina azaldı (oyuncu donuk ama girdi sürüyor).

## Oyun deneyi turu — [DENEY 2026-11-29d] (sahibi, `alex` 663c2fd, 3. tur; sayfa `docs/arsiv/checkup-2026-11.md` sonu)
- **Esc [DENEY, 3 ekran]:** Praven sokağında telefon, hesap makinesi, Excel açıkken Esc: önce oyunun duraklatma menüsü açılır,
  ardından ekran kapanır; sahibi "eskiden de öyleydi" dedi. Yani tek oyunculu görevde `ti_escape_pressed` tetiği motorun
  duraklatma menüsünü **engellemiyor** (önceki [HİPOTEZ] çürüdü); tetik yine çalışıyor (ekran kapanıyor). Gerileme değil.
- **`ti_on_scene_prop_hit` sırası [DENEY]:** tetik hasar düşülmeden çalışır: ilk vuruşta `scene_prop_get_hit_points` hâlâ 300
  verdi, sonraki vuruşlarda azaldı. Hasar 2. tetik parametresindedir (`header_triggers.py:44-48`).
- **Doğurulan yıkılabilir nesne [DENEY]:** `spawn_scene_prop` ile doğan `sokf_moveable|sokf_destructible` nesnede init tetiği
  çalışır ve can kurulur ("Tree ready: 300"); vuruşlar algılanır. Ağaç (`bo_tree_a01`) yalnız belli açılardan vuruş alıyor,
  kitin `dummy_a` hedefi her yönden alıyor (çarpışma gövdesi farkı). `tree_a01` yana devrilince kesik tabanı açık (mesh altı kapalı değil).
- **`agent_set_no_dynamics` [DENEY]:** `1` oyuncuyu yerinde tutar (yürüme hareketi yapar, ilerlemez), `0` geri verir.
- **Kamp:** `$auto_menu` ile dinlenme durunca menü geri geliyor; menüden yeniden dinlenince parti tıklanan yere biraz yürüyüp
  duruyor (neden bilinmiyor). Sahibinin asıl istediği: yoldaşlarla gezilebilen bir kamp sahnesi (yeni sınav).
- **Diğer:** atta koşma/stamina artık yok; yayada sürüyor · şehirde gizlilik uyarısı çıkmıyor; savaşta düşman görünce çıkıyor,
  ama Native yapay zekâsı oyuncuyu uyarıdan çok önce fark edip ok atıyor (bizim görüş modelimiz motorun AI algısından ayrı) ·
  portre 0.20 boyutta çok küçük, konuşma yazısı panelden taşıyor · ekrandaki "Chapter I" yazısı yine çıkmadı.

## Oyun deneyi turu — [DENEY 2026-11-29c] (sahibi, `alex` 444e0b4, yeni oyun; sayfa `docs/arsiv/checkup-2026-11.md` sonu)
- **Çalıştı:** kamp simgesi dinlenirken kampa döner, bitince normale döner · dik ağaç doğar · sinematik kamerası ve
  "oynarken tuş yok sayılır" · portre artık yüz/omuz · bayraklar düz ve eğimli yerde toprağa oturur, yarış/sıralama sürüyor ·
  dost selamı: "my friend" → tık → "Anything else?", evlilik/ziyafet cümlesi gelmedi; düşük ilişkide Native selamı ·
  kamp dinlenmesi, telefon, hesap makinesi açılıyor · yeni oyun hatasız açılıyor.
- **Çalışmadı:** dinlenme haritaya tıklanınca durur ve kamp menüsü geri gelmez ("Break camp" denemez) · ağaçta can çubuğu yok,
  elle/kılıçla vurulamıyor · `agent.no_dynamics = 0` sinematik sırasında oyuncuyu dondurmadı, `= 1` sonrasında oyuncuyu
  "yerinde yürür" hâle getirdi (kit başlık yorumu ters: `header_operations.py:835` "0 = turn dynamics off"; Native düğün
  sahnesi kişiyi `1` ile sabitler, `module_mission_templates.py:4450`) · "Chapter I" yazısı yine yok · portre yazıların
  üstüne, sağa taşıyor · 10.000 altınla da "Build a mill" yok · hesap makinesi açıkken Esc duraklatma menüsünü açtı.
- **Yeni gözlem:** at üstünde Alt basılıyken stamina azalıyor (sprint at kontrolü yapmıyor).
- **Denenmedi:** gizlilik (sahibi: deneme çok katmanlı; şehirde uyarı artık sürekli çıkmıyor).
- **Native kamp akışı [KİT]:** çadır/nesne kurulmaz; kamp = kamp simgesiyle bekleme (`module_game_menus.py:3016-3032`,
  `rest_for_hours_interactive 24*365`). Haritaya tıklayınca dinlenme biter; basit tetik `$auto_menu ≥ 1` ise o menüyü açar,
  yoksa `$g_camp_mode` ile simgeyi normale döndürür (`module_simple_triggers.py:122-140`).

## Oyun bulgularının sınıflanması — 2026-11-29 (kit + üretilen çıktı; ayrıntı ROADMAP A8)
- **Renk değeri bölünüyor [doğrulandı, derleme]:** ekran/olay kodunda `x.color = #RRGGBB` → üretilen değer 1000'e bölünür
  (`#1E1A14` → `1972`, koyu mavi); bildirimsel HUD `color = #…` doğru. Kök `lower/mod.rs:936` + `place_set` `unit_value("int")`.
  Alex ekranlarının "mavimsi" görünüşü buradan (ROADMAP K-RENK).
- **`party.icon = map_icon.x` bölünüyor [doğrulandı, derleme]:** `(store_div, …, "icon_town", 1000)`. Kök `lower/kit.rs:444-457`
  `merge`: okuyucu (`destination` → `int`) ile yazıcı (`map_icon_id` → kimlik) tek `unit` alanını paylaşır (ROADMAP K-SİMGE).
- **Native kamp simgesi [KİT]:** kamp yalnız `$g_player_icon_state = pis_camping` atar (`module_game_menus.py:3020`); her karede
  çalışan basit tetik durumu simgeye çevirip `party_set_icon p_main_party` yapar (`module_simple_triggers.py:2380-2401`), yalnız
  `$g_player_party_icon`'dan farklıysa yazar: elle `party_set_icon` bu tetikçe ezilmez (durum değişene dek).
- **Native diyalog `lord_start` [KİT]:** ilk satırı lordun günlük yorumu (`module_dialogs.py:6094`, `$g_comment_found` hazırlık
  satırında dolar `:128-149`), sonra düğün satırları. `start`'a eklenen satır `lord_start`'a giderse lord iki cümle söyler. UW
  diyalog satırı metni `s61`'e kendi koşulunda yazar; Native hazırlığının `s64-67` yazması onu bozmaz (K2 bu satırda yok).
- **Ağaç [KİT]:** `destroy_tree_a` meshi devrik ağaçtır (kit onu `obstacle_fallen_tree_a` olarak da kullanır, `module_scene_props.py:2287`);
  ayakta ağaç `tree_a01` (`:2347`). Kitin can çubuklu her yıkılabilir nesnesi `sokf_moveable` taşır (`:360,645,875`).
- **Sinematikte oyuncuyu dondurmak [KİT]:** `agent_set_no_dynamics` "required for cut-scenes" (`header_operations.py:835`; UW
  `agent.no_dynamics`). Giriş (WASD/fare) tamamen kesiliyor mu oyunda doğrulanmadı.
- **`pos.z_to_ground_level` yazımı:** kural R2 onu setter yapar; `pos.z_to_ground_level(p)` derlenmez, `pos.z_to_ground_level = p`
  doğru yazmaçla derlenir (ROADMAP K-KONUM-ÇAĞRI).

## Oyun deneyi 5. tur — [DENEY 2026-11-29f] (sahibi, alex, K-RENK/K-SİMGE düzeltmesinden sonra)

- 7 denemenin hepsi çalıştı: ekran arka plan renkleri yazılan renkte (K-RENK oyunda düzeldi); partiye `map_icon.town`
  atanınca haritada şehir simgesi görünüyor (K-SİMGE oyunda düzeldi); sinematikte HUD temiz, gizlilik yazısı sırası, ağaç
  mesajı, eski sinematik yazı yolu çalışıyor. Kalan: konuşma kutusunda yüz biraz küçük (sınav kodu, mikro).

## Ekranlar (presentation) — 2026-11-28
- Motor aynı anda tek presentation gösterir: yeni `start_presentation` açık olanı kapatır. HUD her karede kendini yeniden açtığı için modcunun ekranı açıkken HUD bekletilir (`ui.rs` keep-up koşulu).
- `mesh_white_plane` boyut 1'de ekran biriminin 1/50'sidir (HUD kuralı); `std/ui.uw` `ui.panel` bunu kullanır. Native'in genel pencere arka planı presentation kaydının `background_mesh` alanıdır (`mesh_load_window`, Native'in 15 ekranı).
- **3B görev sahnesinde `background_mesh` tuzağı (`[KİT]` + `[DENEY]`, 2026-12-02):** Native `module_presentations.py` kayıt alanı `mesh_load_window`'u yalnız harita/menü ekranlarında kullanır; 3B görev sunumlarında (`multiplayer_escape_menu:7621`, `battle:9796`) alan `0` bırakılır ve arka plan `ti_on_presentation_load` içinde `create_mesh_overlay` (`ui.mesh(mesh.load_window)`) ile çizilir. Görev sahnesinde kayıt `background_mesh` verilirse `presentation_set_duration, 0` sonrası boş parşömen ekranda kalabilir (Free Company 2. tur #1).
- Esc: Native görev şablonları Esc'yi `ti_escape_pressed` ile yakalar (çok oyunculu kaçış menüsü). Tek oyunculu görevde bu tetik varken motorun duraklatma menüsünü açmaması [HİPOTEZ]; deney CHECKUP'ta.
- Kit `function`/`condition` kuralı: ilk parametresi sonuç olan fonksiyon değerdir; nesne parametresi kendi öznesi değilse argümandır (`ui.mesh(mesh.x)`, `game.is_presentation_active(s)`), nesnenin özelliği değil.

## Flagship mod (examples/company, 2026-11-30): language gaps found while writing it

Found by eight DeepSeek writers and the merge; each is a Q (root-cause council) input, not a patch list.
- Record flags take no kit function: `spr_use_time(1)` must be written as raw bits `rest 268435456` (1 << 28).
- `agent.hit_points += n` is refused ("only takes `=`"); a kit getter/setter pair does not get compound assignment.
- `party.remove_members(t, n)` is an action with no value, though the kit op reports how many went.
- **Spec gap:** CORE-v0 §1 says `stamina.MAX` reaches another feature's const; `company.MAX_RANK` is "unknown name".
- `after NOTE_SPAN seconds` with a plain-number const fails with "expected '{', found 'seconds'" (the const must hold
  a duration); the message does not say so.
- A menu is opened with `.jump()`; `.start()` (a screen's word) says "unknown property" without suggesting `jump`.
- A mod's own dialog state broke the kit build: fixed in `py/uw_runtime.py` (CHANGELOG).
- A method on a call's result (`quest_of(k).succeed()`) does not parse; a `let` in between does.
- [OYUN 2026-11-30] Compiler bugs found by the flagship's first play test, all fixed with tests: early `return` did not
  stop a function; `game.current_scene == scene.x` compared thousandths with an id; a text given to a function showed a
  random game text; object fields took slots inside Native's ranges (A0).
- Main menu and loading look are assets, not Module System (seen in the installed game, 2026-11-30): the launcher picture
  is the module's `main.bmp`; Warband's `Textures/` holds `main_menu_nord.dds`, `loadscreen.dds`, `loadscreen2.dds`,
  `bg2.dds`, `warrider_logo.dds` (a module overrides one by shipping the same name in its own `Textures/`, not yet tried);
  the main menu's button texts are `languages/<lang>/ui.csv` keys (`ui_start_a_new_game`); `module.ini` holds switches
  such as `has_tutorial`. Hiding or moving a main-menu button: no kit or `module.ini` way found yet (engine screen).
