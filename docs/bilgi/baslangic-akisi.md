# Yeni oyunun başlangıç akışı

Yeni Oyun'a basınca motorun ne yaptığı ve UW'nin bu zinciri nereden kesebileceği.

## Sıra

- **[DENEY D4, 2026-11-15]** `game_start` script'i menü 0'dan (`start_game_0`) **önce** çalışır. Kanıt: b varyantında menü 0 açılır açılmaz haritaya geçildi ve parti `game_start`'ın sonuna eklenen taşımayla Praven yanındaydı.
- **[DENEY D4]** Karakter yaratma zinciri bitince motor kendisi menü 1'e (`start_phase_2`) gider. Native kodunda bu menüye atlayan yok ([KİT] `uw explain mnu_start_phase_2`: "used nowhere"). Kanıt: c varyantında menü 1'in gövdesi `change_screen_map` yapıldı; bütün karakter yaratma ekranlarından sonra prolog açılmadı, doğrudan Praven yanında haritaya geçildi.
- **[DENEY D4]** Menü 0'da `change_screen_return` (a) menü 0'ı atlar ama zinciri kesmez: yüz editörü, başlangıç krallığı seçimi, "maceraya atıl" menüsü ve prolog yine geldi. Parti Praven'de değildi: `game_start`'ta yapılan taşımayı sonraki başlangıç akışı eziyor.
- **[DENEY D4]** Menü 0'da `change_screen_map` (b) bütün zinciri atlar, ama karakter boş kalır: ad, yüz, başlangıç eşyası ve istatistik verilmez. Bunları karakter yaratma veriyor.
- **[DENEY 2026-12-05, sahibi, `examples/steve`] (b) YANLIŞLANDI: zincir atlanmıyor, ERTELENİYOR.** Menü 0'da `change_screen_map`
  sonrası oyun Praven yanında haritada başladı; ama **C** (karakter ekranı) açılınca ekran **yaratma kipinde** geldi (ek özellik/
  beceri/silah puanı, "kaydetme yöntemi" sorusu, ad değiştirilebilir), onaylanınca **yüz editörü**, sonra `start_phase_2`
  ("kervana katıl / şehir seç") ve Native'in **tüccar prologu** ("dar sokakta uyandın") geldi. Sonuç: motor "karakter yaratılmadı"
  durumunu kendi içinde tutuyor; menü 0'dan kaçmak bu durumu kapatmıyor. 15 Kasım (b) deneyinde C'ye basılmamıştı.
  Açık: motorun "yaratma bitti" bayrağını kapatan bir işlem/yol (A2.1 derlem taraması, A2.2 `set_player_troop` deneyi).

- **[DENEY 2026-11-15, praven_start]** Aynı kesme UW ile yazılıp `uw build` ile derlendi (`examples/praven_start`): sahibi oyunda doğruladı. "Merhaba maceracı", cinsiyet, geçmiş soruları, isim/istatistik ve yüz editörü Native gibi geldi; prolog (tüccar görevi) gelmedi, oyun doğrudan Praven yanında haritada başladı. UW'nin derleme zinciri oyunda ilk kez kanıtlandı.

- **[DENEY 2026-11-22, Alex D4b ilk deneme]** Menü 0 açılınca doğrudan sahneye atlamak (`set_jump_mission` +
  `jump_to_scene` + `change_screen_mission`) çalışır: oyun Praven sokağında başladı. Ama motor karakter yaratmayı
  **bitmemiş** sayar: (1) karakterde eşya ve beceri yok; (2) haritada parti adı boş, yalnız "(1)"; (3) haritada C ile
  karakter ekranı **yaratma kipinde** açılır (statlar 0, ad değiştirilebilir); onaylanınca motor zinciri sürdürür:
  yüz editörü, sonra menü 1 (`start_phase_2`, "kervana katıl…"). Sonuç: zincirin sonu motorun içinde; kitte onu
  bitiren işlem yok (`header_operations.py`'de yok). Native'in son adımı `choose_skill` → `change_screen_return`.
- **[DENEY 2026-11-22, Alex D4b ikinci deneme]** Menü 0'dan `jump_to_menu mnu_start_phase_2` de yaratmayı
  **bitirmez**: prolog gelmedi ama motor yine kayıt kipi sorusunu, beceri dağıtmayı (ad değiştirilebilir karakter
  ekranı) ve yüz editörünü açtı. Sonuç (iki deneyle): **motorun karakter ekranı + yüz editörü adımı modül
  sisteminden atlanamaz**; atlanabilen yalnız Native'in soru menüleri ve prolog. UW'nin yapabildiği: soruları
  `change_screen_return` ile geçmek (deney a), sabit ad/yüzü motorun adımından **sonra** (`start_phase_2`) vermek.
- **[DENEY 2026-11-22, Alex D4b üçüncü deneme]** Menü 0'da `change_screen_return` + `start_phase_2`'de ad/yüz/parti adı
  + Praven atlaması: motorun karakter ekranı (ad, stat elle) ve yüz editörü bir kez geldi; sonra Praven sokağı, kodun
  yüzü ve kıyafeti doğru, ekrandaki ad yerine kodun adı geçti. Sahibi: "o ekran hiç çıkmamalı, başlangıç statını kod
  vermeli". Bugünkü kanıtla motor sınırı; atlatan bir mod bulunursa yeniden denenir.

## UW için sonuç

- "Karakter yaratma Native gibi, prolog yok, haritada başla" = **menü 1 (`start_phase_2`) gövdesini değiştirmek** (c). Genel `override menu start_phase_2` mekanizmasıyla yapılır, amaca özel komut gerekmez.
- Başlangıç konumunu `game_start`'ta değiştirmek, zincir sürdükçe kalıcı değildir; konum zincirin **sonunda** (c'de menü 1'de) ayarlanmalı. KARAR §5'teki "son söz `game_start`'ta" varsayımı bu yüzden düzeltilmeli.
- Karakter yaratmayı tamamen atlamak (b) mümkün; o zaman ad, yüz, eşya ve istatistik UW kodunda verilmeli.
- Görülmedi / sorulmadı: varyantların "UW sonda ..." mesajı (a'da göründü), `rgl_log.txt`.
- **[DENEY]** menu_demo (gramer 2), 2026-11-15, sahibi oyunda denedi: "sorunsuz çalışıyor". Menü metni değiştirme, seçenek ekleme/değiştirme/kaldırma (`option`, `change option`, `remove option`), `$x = …` hesap ve `if` oyunda beklendiği gibi çalışıyor (`examples/menu_demo`).

## A2.1 araştırma (2026-12-06)

Soru: motor "karakter yaratma bitti" kararını nasıl veriyor, yaratmasız başlayan mod var mı? Kısa cevap: **kitte ve 17 modun hiçbirinde "yaratma bitti" diye bir işlem, bayrak ya da global yok; yaratmayı gerçekten atlayan, kanıtlı bir mod bulunamadı.** Aşağıda bulunanlar ve bilinmeyenler. Yol: kit = `Module_system 1.171/`, derlem = `warband-opensource-mods/mods/`.

### Kit: Native zincirin tamamı

- **[KİT]** `module_game_menus.py:39` `start_game_0` (`mnf_disable_all_keys`, bu yüzden bu menüde C/P/I çalışmaz) → `:45` "Continue" `jump_to_menu mnu_start_game_1` → `:928` `start_game_1` (cinsiyet; `troop_set_type trp_player`, `$character_gender`) → `:955` `start_character_1` → `:1038` `_2` → `:1155` `_3` → `:1290` `_4` → `:1355` `choose_skill`. Dosyanın ilk satırlarındaki not: "The first Menu is the initial character creation menu" (`:36`).
- **[KİT]** Zincirin kapanışı `choose_skill`'in "continue" seçeneğidir: `module_game_menus.py:1960-1971`. Soylu geçmişte `jump_to_menu mnu_auto_return` (`:1964`) ve `start_presentation prsnt_banner_selection`; diğerlerinde doğrudan `(change_screen_return, 0)` (`:1970`). `auto_return` menüsü (`:2011-2016`) yalnız `(change_screen_return, 0)` yapar. Yani menü zincirinin **son işlemi `change_screen_return`**; sonrasındaki karakter ekranı + yüz editörü + `start_phase_2` geçişi **motor kodundadır** (modül sisteminde yok).
- **[KİT]** `start_phase_2` (`:55`): hiçbir yerden `jump_to_menu` ile çağrılmaz (`uw explain` ile uyumlu: yalnız motor çağırır). Seçenekleri `$current_town`, `$g_starting_town`, `$g_journey_string` atar ve `start_phase_2_5` (`:14279`) → `start_phase_3` (`:14293`, tüccar prologu, `$current_startup_quest_phase` 0/1/3'e göre) → `start_phase_4` (`:14325`) zincirine gider. Prolog değişkeni `$current_startup_quest_phase` yalnız `module_game_menus.py:64-114, 14301, 14311, 14327` ve `module_dialogs.py:2487, 25744` yerinde kullanılır; prologu kapatmak için `start_phase_2` seçeneklerinin hiçbiri seçilmeyebilir (gövdeyi değiştirmek yeterli: D4 c deneyi).
- **[KİT]** `script_game_start` (`module_scripts.py:31`): `trp_player` slotlarını, `p_main_party` konumunu (`:36-38`, rastgele eğitim alanı) ve parti adını (`:39-40`) kurar. Yaratma bayrağına dokunmaz. `game_start` menü 0'dan önce çalışır (D4).
- **[KİT]** Yaratmayı bitirdiğini gösteren hiçbir işlem yok: `header_operations.py` içinde `character_creation`/`finish`/`creation` geçen işlem yok (arama sonucu boş); karakterle ilgili olanlar: `set_player_troop` (`:55`), `change_screen_view_character` (`:1086`), `troop_set_face_keys` (`:1409`), `player_set_face_keys` (`:1407`, çok oyunculu), `troop_set_type`. `set_player_troop` kitte yalnız hızlı savaş ve eğitim sahnesinde kullanılır (`module_scripts.py:2274`, hızlı savaş). **Hiçbiri yaratma kipini kapatmak için kullanılmıyor.**
- **[KİT]** Menü bayrakları `header_game_menus.py:14-18`: `mnf_enable_hot_keys` (P, I, C açar), `mnf_disable_all_keys`. Haritada C tuşunu motor işler; menü bayrağı haritada etkisizdir. C'nin "yaratma kipi mi" kararını okuduğu veri **kitte görünmüyor**.

### Derlem: yaratmasız başlayan mod var mı?

- **[DERLEM]** `03-tainted-paths/src/module_game_menus.py:40-67` (`start_game_0`), `:77-83` (kadın), ve `start_phase_2` seçeneklerinde `:150-170`: test kipinde `Quick Start` seçeneği şu sırayı yapar: `script_start_age_sett`, `troop_set_type trp_player`, `party_set_morale`, `tutorial_message -1`, `change_screen_map`. Yani **bizim (b) deneyiyle aynı**; yalnız `$test_mode == 1` iken görünür, yani yayın yolu değil, hata ayıklama kısayoludur. Yaratmanın C'de geri gelip gelmediğine dair kayıt yok; bizim steve deneyine göre gelir (tahmin, doğrulanmadı).
- **[DERLEM]** `01-anno-domini-1257/module_game_menus.py:1155-1182` (`start_game_1`): `$quickstart` ise cinsiyetten sonra `start_character_1..choose_skill`'i atlayıp `jump_to_menu mnu_start_phase_2` (`:1159`, `:1171`). Seçenek ("enable quickstart", `:1176`) `eq,0,1` ile kalıcı gizli ve "yalnız hata ayıklama için". Aynı yapı `04-medieval-conquests/src/module_game_menus.py:3935,3964,...` (`$quickstart` → `start_phase_2`, `:3925-3937`). Bu yol **soruları atlar, karakter ekranı ve yüz editörünü atlatmaz** (bizim Alex D4b 2. denemesi tam bunu yaptı).
- **[DERLEM]** `06-the-last-days/ModuleSystem/module_game_menus.py:124-125`: "dev: quick start" `script_start_as_one` (`module_scripts.py:17541`, kopyalama: tür, eşya, fraksiyon) + `jump_to_menu mnu_start_phase_2`. Yine yalnız geliştirici, `cheat_switch` korumalı. Ayrıca `start_phase_2`'nin gövdesi `$start_phase_initialized` ile bir kez `faction_intro_menu`'ye atlar (`:134-137`): menüyü kendi içeriğiyle değiştiren örnek, yaratmayı kaldıran değil.
- **[DERLEM]** `03-tainted-paths/src/module_game_menus.py:552-560, 8123-8187`: kendi `start_character_5` ve `choose_skill` (`:601`) zinciri, son adım yine `auto_return`/`change_screen_return` (`:686`, `:706-710`). Yani sahip olunan en radikal özel akış bile **Native'in `change_screen_return` kapanışını koruyor**; motorun karakter ekranı + yüz editörü bu kapanıştan sonra geliyor.
- **[DERLEM]** `set_player_troop`: yalnız `01-anno-domini-1257/module_game_menus.py:677, 16965, 16977` (eğitim sahnesi ve savaş, yaratma ile ilgisiz); başka mod yok. `troop_set_face_keys`: `03-tainted-paths/src/module_scripts.py:41767` (lord yüzü), `06-the-last-days/.../module_scripts.py:32524-32525` (klon), `08/09/11` modlarının kanvas kodu: hepsi oyuncu dışı ya da çok oyunculu. **Hiçbir mod oyuncunun yüzünü yaratma ekranından önce koda bağlayıp editörü atlatmıyor.** `change_screen_view_character` yalnız karakter ekranını açar (`01-anno:19720,19867`, `04:31262,31459`), yaratmayı bitirmez.
- **[DERLEM]** `17-nmc-enhanced-module-system` ve `15-economy-mod`: `start_game_0`'ı Native ile aynı (`17:797, 15:39`).

### Sonuç ve en küçük kanıtlı dizi

**Kanıtlı olan, yaratmayı atlatan hiçbir dizi yok.** Kitte ve derlemde "yaratma bitti" bayrağı görünmüyor; yaratma durumu motorun içinde. Kanıtlı kısmi dizi (bugünkü en iyisi, prologsuz ve soru menüsüz):

1. `game_start`: parti konumu, ad (`party_set_name`) ve istatistik (`troop_raise_*`).
2. Menü 0 gövdesi: `change_screen_return` ya da `jump_to_menu start_game_1` → soruları ve `choose_skill`'i atla (AD quickstart `:1159`).
3. `start_phase_2` gövdesi: ad/yüz/konum ver, prologu kes (`change_screen_map`) (D4 c).

Bu dizinin sonunda motor yaratma ekranı + yüz editörünü **bir kez gösterir** (Alex D4b 3. deneme); "hiç göstermeme" kanıtlı değil.

### Bilinmeyenler: oyunda deneyler (sahibi için)

1. **Zinciri tamamlayıp kapanışı elle vermek.** Menü 0 → gerçek Native zincir (cinsiyet, `start_character_1..4`, `choose_skill`), ama son menüde `change_screen_return`'ü kendi kodumuzda ver (yani Native'in kapanışı aynı). Sonra haritada C'ye bas. → Yaratma kipi gelmiyorsa: yaratma bayrağını kapatan şey zincirin **bitmesi**; gelirse bayrak başka yerde. (Taban çizgisi; Native ile aynı olmalı.)
2. **Yaratma ekranının "bir kez" gelmesini kabul edip kapatmak.** Menü 0'da yalnız `change_screen_return`; `start_phase_2` gövdesi `change_screen_map`; ekranlar (karakter ekranı, yüz editörü) çıkınca onayla; sonra haritada C. → C normal ekransa: yaratma **bir kez** gösterilerek tamamlanır; yani en az bir kez ekran kaçınılmaz, sonraki tuzak yok. Gösterilen ekranda statlar kod verdiğidir (kod `start_phase_2`'de verilince ekran çıkmadan önce mi, sonra mı yazılıyor, bak).
3. **`set_player_troop trp_player` + `change_screen_view_character` ile bitirmek.** Menü 0'da stat/ad/yüz ver, `set_player_troop trp_player`, `change_screen_view_character`, onaylayıp çık, `change_screen_map`; sonra C. → Karakter ekranı bu çağrıda "yaratma bitti" sayılıyorsa C normal gelir (A2.2).
4. **Sahne yolu (Alex D4b) + ardından `change_screen_return`.** `jump_to_scene` + `change_screen_mission`, görev bitince (`finish_mission`) `change_screen_map`; C'ye bas. → Yaratma geliyorsa görev yolu bayrağı etkilemiyor (D4b 1. deneme zaten böyle gördü; yalnız dönüş sırasını doğrular).
5. **Kayıtla durumu ayırmak.** (b) yolunda haritaya inip kaydet, oyundan çık, yükle, C'ye bas. → Yaratma kipi yüklemede de varsa bayrak kayda yazılıyor (kalıcı, motor içi); yoksa yalnız oturum durumu.
6. **`rgl_log.txt`'ye bak** (A8.6: bu turda hiç bakılmadı): yaratma kipinin hangi çağrıdan sonra açıldığını log satırı gösterebilir.

**Öncelik:** 2 → 3 → 5. Bunlar "tamamen atlama" için oyun içi kanıt ister; modül sistemi yolu bulunmazsa karar sahibine: (i) ekranı bir kez kabul et, (ii) WSE/`uw_runtime` gibi motor dışı yol (kapsam dışı, Meclis). Kaynağı belirsiz kalan bütün iddialar yukarıda "tahmin" diye işaretlendi.
