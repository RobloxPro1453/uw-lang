# E2 Koltuk 3 — Motor uzmanı (Warband 1.174 davranışı)

> Anayasa: Module System = Assembly, UW = Python. Mekanik kelime yok; motor kelimeleri kitten. Bu koltuk yalnız şunu
> sorar: "önerilen yapının motorda karşılığı var mı, nasıl çalışır, neyi bozar?" Etiketler: **[KİT]** dosya:satır
> (kit = `Module_system 1.171/`), **[DERLEM]** gerçek modda görülen kalıp, **[DENEY gerekli]** oyunda kanıtlanmadı,
> **[DENEY-VAR]** daha önce oyunda kanıtlandı (kaynak verilir).

## 1. Tez

UW v1, motorun **beş kanalını** (tetik, betik, menü/diyalog, sunum, kayıt) dürüstçe gösteren bir Python olmalı: her
dil yapısı bu beşinden birine bire bir iner ve derleyici hangisine indiğini söyleyebilir. Benim bakışımdan en önemli üç şey:
1. **Motorun sabit kuralları dil kuralı olur, gizlenmez:** tek ön-sunum, koşul/gövde ayrımı, iki ayrı saat, `game_*`
   dönüş kanalları. Bunlar derleyici hatası/uyarısı olarak yüzeye çıkmalı, sessizce "düzeltilmemeli".
2. **Kayıt (.sav) sözleşmesi derleyicinin malıdır:** global sırası, slot numarası, kayıt (record) sırası, tetik sırası
   kilitlenir; kanıtlanmamış olan (hızlı metin, tetik durumu) kanıtlanana dek "kaydedilmez" varsayılır.
3. **Yazmaç ve "yükleme kancası yok" gerçeği:** derleyici yalnız Native'in hiç kullanmadığı kaynakları kendine ayırır;
   eski kayıt göçü Native'in kendi `$bug_fix_version` deyimiyle yapılır, uydurma `on load` ile değil.

## 2. Motor gerçekleri (her öneri bunlara dayanır)

| # | Gerçek | Etiket |
|---|---|---|
| G1 | Tetik = 5 alan: kontrol aralığı, gecikme, yeniden kurma, **koşul bloğu**, **sonuç bloğu**; koşul boşsa doğru sayılır | [KİT] `module_triggers.py:12-21`, `header_triggers.py:329-333` |
| G2 | Gecikme (`delay`) > 0 ise sonuç, koşul doğru olduktan N sn/saat **sonra** çalışır; araya yerel/yazmaç taşınmaz. Native zafer kontrolü `1, 60, ti_once` | [KİT] `module_mission_templates.py:691-704`; taşımama [DENEY gerekli] |
| G3 | `simple_triggers` "durum saklamaz"; eski tip `triggers` (harita) saklar ⇒ eski tip tetiklerin sırası/durumu kayıtta olabilir | [KİT] `module_simple_triggers.py:13`; kayıtta olduğu [DENEY gerekli] |
| G4 | Basit tetik aralığı `0` geçerli (her denetimde); Native kullanıyor ⇒ haritada kare-benzeri dağıtıcı motor sınırı değil, UW seçimi (`time.rs:140` 1.0'a çakılı) | [KİT] `module_simple_triggers.py:58,99,149,179` |
| G5 | İki saat: oyun saati `store_current_hours` (harita), görev saatleri `store_mission_timer_a/c(_msec)` + `reset_mission_timer_*` (görev başına) | [KİT] `header_operations.py:1273,1329-1339`; görevde oyun saatinin durduğu [DENEY gerekli] |
| G6 | Olay tetikleri negatif aralıklı ve tabloya bağlı: `ti_on_agent_*` yalnız görev şablonu, `ti_on_scene_prop_*` yalnız sahne nesnesi, `ti_on_init_item/weapon_attack/missile_hit/shield_hit` yalnız eşya, `ti_on_init_map_icon` yalnız harita ikonu, `ti_simulate_battle/party_encounter` yalnız basit tetik (eskimiş) | [KİT] `header_triggers.py:12-130` (her satırın "can only be used in" yorumu) |
| G7 | `ti_on_agent_hit`: param1-3 + `reg0` = silah, `pos0` = darbe; **trigger result ≥0 hasarı değiştirir** | [KİT] `header_triggers.py:28-35` |
| G8 | 49 `game_*` kancası; dönüş kanalı: `set_trigger_result` / `set_result_string` / `s0` / `reg0`; 8 kancada yorum "reg0" der, gövde **ikisini birden** yazar (`assign reg0` + `set_trigger_result, reg0`) | [KİT] `kit-meta/hooks.toml` (üretilmiş), örn. `module_scripts.py:4113-4114`; motorun hangisini okuduğu [DENEY gerekli] |
| G9 | Yükleme kancası yok: ne `ti_*` ne `game_*` adında load/save; Native eski kayıt düzeltmesini 0-aralıklı basit tetikte `$bug_fix_version` ile yapar | [KİT] `header_triggers.py` (grep), `module_simple_triggers.py:56-62` ("fix ... in older savegames") |
| G10 | Kayıt globali numarayla saklar (seed `variables.txt`); slotlar ve parti durumu saklanır (G9 yorumu kanıtı); yereller ve yazmaçlar saklanmaz | globaller [KİT dolaylı], slot [DERLEM `docs/bilgi/maden/data-modeling.md`]; hızlı metin [DENEY gerekli] |
| G11 | Tek ön-sunum: yeni `start_presentation` açığı kapatır; **ama** `start_background_presentation` ayrı bir kanal (yalnız oyun menüsünde) | [DENEY-VAR] `docs/KNOWLEDGE.md:59`; arka kanal [KİT] `header_operations.py:364`, ikisi aynı anda [DENEY gerekli] |
| G12 | Döngüden çıkış yok; Native deyimi üst sınır değişkenini 0 yapmak (`#break`) — o turun kalanı yine çalışır | [KİT] `module_scripts.py:9860,12395,12419` |
| G13 | `try_for_agents` "pos0 kullanma" | [KİT] `header_operations.py:27` |
| G14 | Yazmaçlar: `reg0..reg63, reg65` (reg64 tanımsız), `s0..s67`, `pos0..pos63`. Native `reg52-59`'u kodda hiç kullanmaz (yalnız yorumda), `s60-67`'yi 182, `pos60-63`'ü 33 satırda kullanır; **Native diyalogları `s64-s67`'ye "my Lord/Sir" yazar ve sonraki satırlar okur** | [KİT] `header_common.py:426-630`, `module_dialogs.py:152-162`, `module_scene_props.py:753` (reg60) |
| G15 | Kayıt kimliği = liste sırası; ilk kayıtlar hardwired (`trp_player`…, `menu_start_game_0`, 670 animasyon) | [KİT] `kit-meta/hardwired.toml`; `module_game_menus.py:35` |
| G16 | **Menü 1 (`start_phase_2`) de hardwired ama `hardwired.toml`'da yok:** Native kodu ona hiç atlamaz (`ID_menus.py:2`), motor yaratma zinciri bitince açar | [KİT] grep; [DENEY-VAR] `docs/bilgi/baslangic-akisi.md:8` |
| G17 | Karakter ekranı + yüz editörü motorun içinde; kitte "yaratmayı bitti say" işlemi yok. Menü 0'dan kaçış (map/jump) yaratmayı **bitmemiş** bırakır: C ekranı yaratma kipinde açılır, ad değişir, parti adı boş | [DENEY-VAR] `baslangic-akisi.md:14-28`; [KİT] `header_operations.py` (grep: yok) |

## 3. Dil v1 önerisi (motor bakışından)

**3.1 Tür modeli.** Sayı, nesne kimliği (tür etiketli), evet/hayır motorda tek tamsayıdır; derleyici türü tutar. Metin
motorda **değer değildir**: ya yazmaçtır (`s0..s67`, ömrü tek blok) ya nesne adıdır (kalıcı). Öneri:
```
var title: text = "Alex"        // kalıcı: gizli birliğin adı (bugünkü yol, KNOWLEDGE:24)
let msg = "Gold: {gold}"        // geçici: blok içi yazmaç, blok/`wait` sınırını geçemez (derleme hatası)
let p: position = agent.position // pos yazmacı; `wait`/olay sınırını geçemez
```
Anlam: `text` kalıcıysa troop adı, geçiciyse derleyicinin yazmacı. **Yazmaç havuzu değişmeli:** bugün UW `s60..s67`
döndürüyor (`lower/mod.rs:455,3075`); G14'e göre bu Native diyaloglarındaki `s64-67`'yi ezer. Derleyici havuzu
"Native'in hiçbir satırının okumadığı" yazmaçlara daraltmalı (adaylar atlas'tan sayımla seçilir), çağrı sınırında
(Native betiğe `call`) canlı yazmaç varsa uyarı vermeli. `position` için aynı kural: `pos60-63` Native'de 33 satır.
Demet ve `class`: motorda karşılığı slot şeridi (stride) — `class Order { troop: troop; count: int }` = `list` blokta
ardışık slotlar. Yeni motor kavramı yok. Turnusol: geçti (veri yapısı, mekanik değil).

**3.2 `wait` / zamanda akan kod.** Motorda iki zemin var: (a) tetiğin `delay` alanı (G2), (b) global + zaman damgası
deyimi (E1-03 derlem 1-4). (a) yerel taşımaz ve tetik başına tek; o yüzden **(b) seçilmeli:**
```
fn intro() { show("Ready?"); wait 3 seconds; show("Go!"); wait 1 hour; show("Later") }
```
Derleyici: adım numarası globali + uyanma zamanı globali + `wait` arasında yaşayan her `let` için global/slot dökümü.
Motor kuralları: `seconds` yalnız görev saati (G5) — haritada akmaz, görev bitince sıfırlanır; `hours` yalnız oyun
saati. **Karışık saat tek `wait` zincirinde serbest olmalı ama her `wait` hangi saate bağlı olduğunu raporlamalı.**
Görev içinde başlayıp görev biterken bekleyen `seconds` beklemesi: ya iptal ya oyun saatine düşme — tanımlı seçilmeli
(öneri: iptal + derleyici uyarısı). Metin/konum yerelleri `wait`'i geçemez (3.1). Kayıt: bekleyen adım globaldedir,
yani kaydedilir (G10); `seconds` beklerken kaydedip yüklemek [DENEY gerekli, deney 7].

**3.3 Koşullu sistem / etkinlik.** Motorda "etkinlik" yoktur; her tetik bir tabloda durur. İki gerçek kanal:
(i) **yer** — tetiği yalnız seçilen görev şablonuna koymak (`MissionTarget::Named`, CLI hazır, üretici yok:
`lib.rs:63-67`); (ii) **koşul** — koşul bloğunda bir global (G1: koşul ucuz, sonuç çalışmaz).
```
in mission_template.arena_melee_fight { on agent_hit(a, by, dmg) { ... } }   // (i) yer: yalnız o şablon
system stamina when stamina_on { ... }                                      // (ii) koşul: her tetiğin koşul bloğuna `eq $flag 1`
```
`when` yan etkisiz olmalı (koşul bloğunda `set_trigger_result` vb. yasak); derleyici bunu denetlemeli (E1-03 c2 açık).

**3.4 Olay adları tabloya bağlıdır (G6).** `on <tablo>.<olay>` biçimi; derleyici `header_triggers.py`'deki "can only be
used in" yorumundan tablo eşlemesini üretir (atlas'a eklenecek bir alan, yeni kelime değil). Bugün `on mission.init_item`
vb. hatasız geçip hiç tetiklenmeyecek bir yere düşüyor (E1-03 a) — **v1'de derleme hatası.** Eşya olayı:
`on item.<ad>.weapon_attack(a) {}` → o eşya kaydının tetik listesi; harita ikonu aynı biçim.

**3.5 `game_*` kancaları ve dönüş değeri.** Genel tek yapı: kanca bir fonksiyondur, `return` kanalı kitten bilinir.
```
override fn game.get_troop_wage(troop: troop, party: party) -> int { return native() * 2 }
```
Derleyici: `return x` → hooks.toml'daki **bütün** kanallar (G8: `reg0` + `set_trigger_result` ikisi birden, Native gibi);
`-> text` olan (`game_get_date_text`, result_string) için `set_result_string`; `s0` kanalı için `s0`. `native()` =
Native gövdesini ayrı betiğe taşıyıp çağırmak (`replace_body` + yeni betik; runtime hazır, E1-05). Kanca motorun sıcak
yolunda: `get_*_price_factor` ve `get_party_speed_multiplier` her karede/her eşyada çağrılır [DENEY gerekli]; `wait`
ve sunum işlemleri kanca içinde **hata**. Turnusol: geçti (49 kancanın hepsini tek kural kapsar).

**3.6 Native ezme (override / wrap / disable).** Motor kuralı G15: kimlik = sıra ⇒ **asla silme, boşalt.**
- `override menu.start_phase_2 { ... }` = kayıt yerinde kalır, alanlar değişir.
- `wrap script.X { before {..}; native(); after {..} }` = `prepend_ops/append_ops`.
- `disable` = gövdeyi/seçeneği boşalt; seçenek için koşula `(eq,1,0)` koy (Native'in kendi gizleme deyimi:
  `module_game_menus.py:125`).
- Adsız diyalog satırı: motorda kimlik yok; v1 kimliği = (başlangıç durumu, o durumdaki sıra, **içerik parmak izi**).
  Parmak izi tutmazsa kaynak satırıyla hata.

**3.7 Kayıt (record) tanımı, `like`'sız.** Derleme zamanı kuralı: yeni kayıt tablonun **sonuna** (G15); hardwired
konumlar (G15, G16) `base = "empty"`'de de dolu olmalı, derleyici eksikse hata vermeli. **`hardwired.toml`'a
`menu_start_phase_2` (konum 1) eklenmeli** (G16) — bugün sıfırdan modda kaybolursa motor yanlış menüyü açar.

**3.8 Görev şablonu tanımı.** Motor biçimi: kimlik, `mtf_*` bayrakları, tür, metin, giriş noktası demetleri
(`entry, mtef_*, af_*, aif_*, sayı, ≤8 eşya`), tetik listesi (E1-10 N2). Öneri:
```
mission_template duel { flags = mtf_battle_mode; entries = [ entry(0, mtef_team_0 | mtef_scene_source, af_override_horse), entry(1, mtef_team_1) ]
  on agent_killed_or_wounded(a) { ... } every 1 second { ... } }
```
İçindeki `on/every` yalnız bu şablona iner (3.3-i). Sayılar (`entry 0..`) sahnenin giriş noktalarına karşı
denetlenemez (sahne dosyası ikili) → [DENEY gerekli].

**3.9 Derleme zamanı (`comptime`).** Motorda hiç maliyeti yok; tek motor kısıtı: üretilen sabitler tamsayı ve
`header_*` sınırları içinde (ör. `mtf_*` 12 bit dışı bayrak tuhaflığı, E1-10 c6). Kararsızım: koltuk 1/2'ye bırakırım.

**3.10 Döngü kontrolü.** `break` = Native deyimi (G12): üst sınır yerelini 0 yap + turun kalanını bayrakla atla.
`try_for_agents/parties/prop_instances` sınırsızdır → `break` yalnız bayrakla (döngü yine sonuna kadar döner;
maliyeti raporlanmalı). `while c {}` = `try_for_range` büyük sınır + break; **sonsuz döngü motoru dondurur**, derleyici
üst sınır ister (`while c max 10000 {}`) ya da varsayılan sınır koyar [DENEY gerekli: tek karede kaç tur donmaz].

**3.11 Modül / ad alanı.** Motor adları düzdür (`script_x`, `$g_x`); UW `uw_<modül>_<ad>` öneki zorunlu (bugün
`uw_<feature>_`) ve **global sırası `variables.lock`'ta**: modül yeniden adlandırılınca globalin numarası değişmemeli
(kayıt bozar). Öneri: kilit ada değil, (modül kimliği, ad) çiftine; yeniden adlandırma `uw rename` ile kilidi taşır.

**3.12 Hata modeli.** Motorda istisna yok; işlem başarısızsa (koşul işlemi) blok sessizce durur, `try_begin` dışında
sonraki satırlar atlanır. Öneri: derleyici her kullanıcı ifadesini kendi `try_begin`'ine sarar (bugün dağıtıcıda var,
`time.rs:165-169`); "koşul işlemi gövde ortasında" (ör. `agent_is_alive` sonucu kullanılmadan) uyarı. Çalışma zamanı
hatası (sınır dışı liste) = `display_message` + `rgl_log` ile `--debug` kipinde.

**3.13 Eski ön yüz (`uw_syntax`).** Motor açısından tek değer: `override/change option/remove option` oyunda kanıtlı
(`baslangic-akisi.md:36`, menu_demo). Emekli edilmeden önce bu üç işlem yeni ön yüzde **aynı Patch'i** üretmeli ve
menu_demo yeni sözdizimiyle yeniden oyunda denenmeli (deney 9).

**3.14 Karakter yaratma (sahibinin sorunu).** Motor tarafı G16-G17: ekran atlanamaz; UW'nin yapabileceği en iyisi
"Native soruları geç + sonuçları motorun adımından **sonra** yaz" (bugünkü Alex). "C ekranında ad değişiyor"un nedeni:
yaratma bitmemiş sayılıyor (menü 0'dan doğrudan kaçış) ya da motor yaratma kipindeyken ad yazılıyor. Bu dil işi
değil; ama v1'de `override menu.start_game_0`'ın yanında derleyici bilgisi: "bu menüden `screen.map/mission` motorun
yaratma adımını bitirmez" uyarısı (kit yorumu + deney kanıtı, atlas notu). Denenmemiş tek yol: `set_player_troop`
(`header_operations.py:55`) ile önceden hazırlanmış bir birliğe geçmek [DENEY gerekli, deney 1].

## 4. Yol haritası önerisi

A–O sırası korunur; üç değişiklik:
1. **A'ya "motor kuralı kapısı" adımı (yeni A0):** G6 tablo-olay eşlemesi, G14 yazmaç havuzu düzeltmesi, G16
   hardwired eklemesi. Üçü de küçük, üçü de bugün sessiz hata üretiyor; `wait` (D) ve `override` (E)'den önce.
2. **M (kayıt uyumu) D ve E'den önceye bölünsün:** M1 = "eski kayıt yükleniyor" deneyi + tetik sırası kilidi
   (G3). `wait` globaller, `override` kayıt sırası ekler; ikisi de kayıt sözleşmesini büyütür, önce sözleşme kanıtlanmalı.
3. **H'ye "kanca sıcak yol ölçümü":** `game_get_*` her çağrıldığında sayaç (debug), maliyet raporu.
Eksik adım: **görev şablonu tanımı (H6) C'ye çekilsin** — koşullu sistemin "yer" kanalı (3.3-i) şablon hedeflemeye
dayanır; şablon tanımı ve `in mission_template` aynı iş.

## 5. Riskler ve açık sorular (hepsi deneyle kapanır)

| Risk | Kapanış |
|---|---|
| R1 UW `s60-67` Native diyalog `s64-67`'yi ezer (adres metinleri bozulur) | Deney 4 + atlas sayımı |
| R2 Hızlı metin numarası kayıtta saklanıyorsa sıra kayması eski kaydı bozar | Deney 6 |
| R3 Eski tip `triggers` durumu kayıtta: UW ileride buraya eklerse sıra kilitlenmeli | Deney 8 |
| R4 `game_*` kancasında motor `reg0` mı `trigger_result` mı okuyor (G8) | Deney 5 |
| R5 `wait seconds` haritada akmaz; görev sonu davranışı tanımsız | Deney 7 |
| R6 `while` donma sınırı bilinmiyor | Deney 10 |
| R7 Ön-sunum + arka-sunum aynı anda (HUD'u kaybetmeden menü ekranı) | Deney 3 |
| R8 Basit tetik `0` aralığı haritada gerçekten kare başı mı, duraklamada çalışıyor mu | Deney 2 |

## 6. Kırmızı çizgilerim

1. **Motorda karşılığı olmayan olay/kanca adı yok** (`on load`, `on save`, `on mission_end` genel olayı): yükleme
   göçü `$bug_fix_version` deyimiyle (G9) kullanıcı kodunda/std'de yazılır; derleyici olay uydurmaz.
2. **Kayıt sırası değiştiren hiçbir derleme sessiz geçmez:** Native kaydı silen `disable`, kilitsiz global, kilitsiz
   tetik sırası, yeniden adlandırmada numara kayması = derleme hatası.
3. **[DENEY] işaretli motor davranışı "kesin" diye belgeye ya da hata mesajına girmez;** derleyici Native'in
   kullandığı yazmacı "boş" sayamaz (sayımla seçer).

## 7. Sahibinin oyunda yapacağı deneyler (sıralı; her biri tek küçük UW programı, `uw build --debug`)

1. **`set_player_troop` ile yaratmayı atlama:** menü 0 girişinde hazır bir birliğe (ad/yüz/stat dolu) `set_player_troop`,
   sonra `change_screen_map`. Bak: C ekranı yaratma kipinde mi, ad değiştirilebiliyor mu, parti adı dolu mu.
2. **Harita kare tetiği:** `every 0` basit tetik bir sayaç artırsın; 10 sn haritada bekle, duraklat (boşluk) ve
   menüde dur; sayaç ekranda. Bak: kare başı mı, duraklamada/menüde artıyor mu.
3. **İki sunum:** bir oyun menüsünde `start_background_presentation A` + seçenekle `start_presentation B`. Bak: A görünür kalıyor mu.
4. **Yazmaç çakışması:** bir köy büyüğüne `talk` satırı ekle, içinde `{s64}` yazan UW metni kullan; sonra Native'in
   "my Lord" satırına geç. Bak: hitap bozuluyor mu.
5. **Kanca kanalı:** `game_get_troop_wage` yalnız `reg0 = 999` (trigger_result yok) ve tersi iki derleme; parti ekranında
   ücret. Bak: motor hangisini okuyor.
6. **Hızlı metin kaydı:** kaydet; yeni bir `"@..."` mesajı öne gelecek şekilde ekle, derle; eski kaydı yükle. Bak: eski
   mesajlar doğru metni mi gösteriyor (kayıtta saklı metin var mı: ör. not/log satırları).
7. **`wait` ve kayıt:** görevde `wait 30 seconds` başlat, 10. sn'de kaydetmeyi dene (görevde kayıt yok ⇒ haritada `wait 2
   hours` ile tekrarla), yükle. Bak: kalan süre korunuyor mu; görevden çıkınca `seconds` beklemesi ne oluyor.
8. **Eski tip tetik durumu:** `triggers` listesine `ti_once` bir tetik (UW dışı elle değil: kit derleme yoluyla) ekle,
   tetiklensin, kaydet, tetiği listede öne kaydır, yükle. Bak: yeniden tetikleniyor mu / başka tetik susuyor mu.
9. **menu_demo yeni sözdizimi:** `override/change option/remove option` yeni ön yüzle; oyunda menu_demo ile aynı görünüm.
10. **Döngü sınırı:** bir tuşla `try_for_range 0..N` boş döngü, N = 1e5, 1e6, 1e7; donma süresi.
11. **Eski kayıt yüklenir mi (S1):** derle, kaydet; bir modül + bir `list` + bir slot alanı ekle, derle; eski kaydı yükle.
12. **Görevde oyun saati:** görev başında ve 60 sn sonra `store_current_hours` göster. Bak: değişiyor mu.
