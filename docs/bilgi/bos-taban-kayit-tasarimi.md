# Boş taban hardwired kayıtları — tasarım (Tur2-T5, 2026-12-11)

**Durum: TASARIM.** Bu belge uygulama değil; boş tabanın (`base = "empty"`) eksik halkası olan
61 hardwired kaydın tohumlanmasını tasarlar. Uygulama meclis kararından sonra, pilot tabloyla başlar.
Kod tarafı hazır olanlar: `SeedPlan`/`SeedRecord` tipi ve `with_seeds`/`check_patches` kablolaması
(`core_build_empty.rs`), hook script tohumları (SAL-C13, bağlı), envanter
(`core_build_hardwired.rs::HARDWIRED_PLACEHOLDERS`, yalnız kendi testlerinde kullanılıyor).
Eksik olan tek halka: `core_build.rs`'deki `records: Vec::new()` — kayıtların bütün değerleriyle
üretilmesi.

## 1. Envanter (ölçüldü, 2026-12-11)

`kit-meta/hardwired.toml`'daki 62 `[[record]]` (61 yer-tutucu + animations çapası; animations
`fill = "kit"` kuralıyla bütünüyle kitten miras alınıyor, bu tasarımın dışında).
Şema alanlarının kaçı türetilebilir default taşıyor (`zero`, `none = 0`, enumsuz `flags:`,
`list:` — `uw_atlas` schema_default kuralları), kaçı required-eksik kalıyor:

| Tablo | Kayıt | Şema alanı | Default'lu | Optional | Required-eksik alanlar |
|---|---:|---:|---:|---:|---|
| troops | 4 | 16 | 5 | 2 | id, name, plural_name, reserved, faction, attributes, weapon_proficiencies, skills (+1) |
| items | 17 | 10 | 2 | 1 | id, name, meshes, item_flags, item_capabilities, value, item_stats |
| skills | 22 | 5 | 1 | 0 | id, name, maximum_level, description |
| factions | 3 | 7 | 1 | 1 | id, name, faction_flags, coherence, ranks |
| party_templates | 4 | 7 | 1 | 0 | id, name, party_flags, faction, personality, stacks |
| parties | 3 | 12 | 5 | 1 | id, name, party_flags, faction, personality, initial_coordinates |
| mission_templates | 2 | 6 | 1 | 0 | id, mission_type, description, spawn_records, triggers |
| menus | 2 | 6 | 0 | 0 | id, flags, text, mesh_name, operations, options |
| strings | 4 | 2 | 0 | 0 | field_1, field_2 |

Notlar:
- `id` alanı her tabloda required görünür ama **boşluk değildir**: kimliktir, `engine_id`'den
  doldurulur (envanter modülü bunu söyler). Gerçek eksik = listedeki diğer alanlar.
- Menus tablosu en fakiri: 6 alanın hiçbiri default'lu değil.
- Skills konumsal değildir: 22 kayıt 0,1,2, 8..17, 23..27, 33..36 konumlarında; aralar
  başlangıçta kullanıcı kayıtlarına bırakılmıştı, Tur2-T14'te atlas token'larıyla dolduruldu
  (37 konumun tamamı tohumlanıyor, aşağıda §4).

## 2. Seçenekler

**A — Şema default'u + id + tablo bazında tasarlanmış yer-tutucu değerler (önerilen).**
Her tablo için, required alanların her birine tasarım zamanı yazılmış sabit bir değer
(uymayan her şeyi reddeden bir tablo; değerler kod incelemesinde görünür). Üretim:
envanter → şema default'ları + id + tablo tablosu → `SeedRecord.value` (Python liste literali,
tabloda alan sırasıyla — `records` decode'unun bildiği sıra). Avantaj: Native değeri kopyalanmaz,
her değer gözden geçirilebilir. Dezavantaj: menus/mission_templates gibi tablolarda değerlerin
motor tarafından nasıl okunduğu I1 oyun deneyiyle doğrulanmalı.

**B — Native değerlerini kopyala (reddedilmeli).** Boş tabanın anlamı Native'siz dünyadır;
kopya hem ilkeyi bozar hem de "sıfırdan dönüşüm" iddiasını yalanlar. Animations'ın `fill = "kit"`
istisnası zaten ayrı kuraldır, model yapılmamalı.

**C — Minimum alan, kalanı boş/0 (reddedilmeli).** Motor her alanı okur; anlamsız değerler
oyunda çökme/bozulma olarak döner ve deney bunları tek tek bulmak zorunda kalır. A da aynı riski
taşır ama değerler tek tek seçildiği için deneyi daraltır.

## 3. Önerilen yol (pilot → genişletme)

1. **Pilot: strings tablosu** (4 kayıt, 2 alan: field_1/field_2). A yolu uygulanır:
   `core_build_hardwired`'den `SeedRecord` üreten fonksiyon + `SeedPlan{records}` bağlanır;
   `validate_against` (module/var atlas kontrolü) ve `with_seeds` zaten bağlıdır, kayıtlar
   boşken no-op oldukları doğrulanır.
2. **I1 deney belgesi** (`docs/bilgi/bos-taban.md`, hâlâ yok): pilot derleme oyunda açılır mı,
   strings motor tarafından nasıl okunuyor — sonuçlar yazılır.
3. Pilotu tutan değer tablosu şablonu diğer tablolara kopyalanır; menus en sona kalır
   (operations/options alanları en karmaşık olanlar).
4. Kullanıcının kendi `new <kind>.<name>` kaydı yer-tutucuyu değiştirir
   (`SeedPlan::without` zaten var; `effective_placeholders` envanteri besler).

## 4. Pilot koşuldu (2026-12-11) ve duvar bulundu

`seed_records_pilot` yazıldı (strings: field_1 = uw_name, field_2 = "" / no_string için
"NO STRING!") ve boş taban planına bağlandı. Duman koşusu (`uw new --empty` + `uw build --no-install`):
derleyici tarafı tamam, **kit koşusunda takıldı** — üretilen `module_strings.py`,
`_uw.add_entry(strings, ["no_string", "NO STRING!"])` satırında
`UwRuntimeError: new entry 'no_string' clashes with an existing name` verdi.
Sebep: boş taban hâlâ Native tablo listeleri üzerine yama yapıyor; tohumların listeyi
değiştirmesi (base-list replacement) mekanizması yok. Bu, I durağının neden sıfır kredide
olduğunun somut karşılığıdır.

Geri alma: kablolama `records: Vec::new()`'a döndürüldü (yorumda kayıtlı);
`seed_records_pilot` + pin testi hazır duruyor. Geri alma sonrası koşuda aynı duvar
script tohumlarında da görüldü (`game_start` clash) — yani boş tabanın tam derlemesi
pilot öncesinde de çalışmıyordu (önceden var olan durum; bin testleri yeşil çünkü tam
kit koşusu içermiyorlar).

**Düzeltme (Tur2-T11, aynı gece):** base-list replacement eklendi — `Checked.empty_starts`
(module,var listesi) emit'te Native importundan hemen sonra listeyi `[]` olarak yeniden
bağlıyor; tohum patch'leri listenin başına konum sırasıyla oturuyor. Kablolama geri açıldı
(`seed_records_pilot` + hook scriptleri). Duman koşusu (`new --empty` + `build --no-install
--modules …`): kit derlemesi geçti (32 dosya), `base.lock` yazıldı, çıkış `done` ile bitti —
**boş tabanlı proje ilk kez tam derlemeyle tamamlandı.** Kalanlar: yalnız tohumlanan tablolar
(strings + scripts) boş başlıyor; diğer tablolar hâlâ Native tabanlı ve harita preset'i
R3 kararı bekleyen Native kopyası. Oyun içi davranış I1 deneyi (sahibi) bekler.

**Skills genişletmesi (Tur2-T14):** skills tablosu da tohumlandı — motor skilleri indeksle
okuduğu için 37 konumun tamamı (22 adlandırılmış + reserved/persuasion/looting dolguları,
atlas token kimlikleriyle) `[token, token, 0, 10, ""]` değerleriyle dolduruldu; konumlar
kit yerlerinde kaldı. Duman koşusu yine yeşil (tam derleme). Oyun içi anlamı I1 bekler.

**Factions denemesi ve duvarı (Tur5-T19):** factions pilot değerleri tasarlandı
(`[token, token, 0, 0, [], []]` — kimlik tokenı, pilot sıfırlar, şema varsayılanı boş ilişkiler,
opsiyonel renk yok) ve bağlandı; duman koşusu kit'in `NameError`'ıyla öldü: hâlâ Native tabanlı
items listesi `fac_kingdom_2` gibi faction id'lerine referans veriyor, factions boş başlayınca
o adlar yok. Kablolama geri alındı (strings+skills derlemesi aynen yeşil, yeniden ölçüldü);
koruma testi factions'ın tohumlanmadığını pinliyor. Çıkış yolu: referans veren tablolar
(items başta) boş tabana geçince factions tohumu bağlanır — tablo sıralaması bağımlılık
sırasıyla gider, tek tek tablolar bağımsız tohumlanamaz.

**Items tasarımı ve referans envanteri (Tur6-T22, ölçüm 2026-12-11; uygulama bu dilimde yok):**
Items şeması 10 alan: `id, name, meshes, item_flags, item_capabilities, value, item_stats,
modifier_bits (default 0), triggers (optional), sold_in (default [], optional)`. 17 hardwired
item için pilot değer önerisi (A yolu, henüz bağlanmadı): id/name kimlik tokenı (`uw_name`),
`meshes = []`, `item_flags = 0`, `item_capabilities = 0`, `value = 0`, `item_stats = 0` (paketli
parçaların hepsi 0), `modifier_bits = 0` (şema default'u), `triggers` ve `sold_in` yazılmaz
(kit girişleri de 8 alanla bitiyor). Literal biçimi: `[token, token, [], 0, 0, 0, 0, 0]`.
Risk: `item_flags = 0` tip bitini (`itp_type_*`) boş bırakır; `process_items` / motor bunu nasıl
okur, I1 deneyi söyleyecek.

Referans yönleri (kit kaynaklarında ölçüldü, `Module_system 1.171/*.py`):
- **Items → factions:** yalnız 5 faction id'si (`fac_kingdom_1/2/3/5/6`), `sold_in`
  listelerinde. Yani T19 duvarı items'ın KENDİSİ değil, factions tablosunun boşalmasıydı.
- **Diğerleri → items:** troops 404, scripts 378, menus 142, mission_templates 76, dialogs 43,
  simple_triggers 25 ayrı `itm_` adı. Items'ı tek başına boş başlatmak bu listeleri kırar.

Buradan çıkan sıra önerisi:
1. **Factions v2 önce:** yalnız 3 hardwired değil, atlas'taki 34 konumun tamamı token
   kimliğiyle doldurulur (skills'in 37 konum deseni). 5 kingdom id'si tanımlı olacağından
   items'ın `sold_in` referansları çözülür; T19 duvarı items'a dokunmadan aşılır.
2. **Items sonra, ama döngü var:** troops ↔ items birbirine referans veriyor (troop
   envanteri `itm_*`, item `sold_in` faction). Döngüyü kıran genel desen **referans doldurma**:
   bir tablo boş başlarken, başka tabloların referans verdiği id'ler hedef tabloda token
   pilotlarıyla tanımlı kalır (items'ta 620 atlas konumunun tamamı gibi). Bu, skills
   dolgusunun tablolar-arası genellemesidir; Tur 7 dilimi olarak ayrıca tasarlanmalı
   (üretim büyüklüğü + I1 riski orada ölçülür).

**Factions v2 uygulandı (Tur7-T25):** adım 1 yukarıdaki gibi yapıldı — 34 konumun tamamı
token kimliğiyle tohumlandı (`[token, token, 0, 0, [], []]`), pin testi kondu ve boş tabanlı
projenin tam derlemesi yeşil bitti (items'ın `fac_kingdom_*` referansları çözülüyor). T19
duvarı bu desenle aşıldı; oyun içi anlamı I1 bekler.

**Referans-doldurma ölçümü (Tur7-T27, 2026-12-11):** items için 620 atlas konumunun tamamını
token pilotuyla doldurmanın maliyeti ölçüldü: üretilen literal metni **35.670 bayt** (620 satır;
kitin `module_items.py` dosyasının tamamı 184.557 bayt, yorumu ve öteki kodu dahil). Literal-only
bir dosyayı Python 3 ile çalıştırmak ~0,08 sn (3 deneme; alt sınır göstergesi — kit derlemesi
zaten Native listelerin tamamını ayrıştırıyor, ek yük bunun yanında ihmal edilebilir). Factions
v2 dolgusu 1.559 bayt. Sonuç: boyut/zaman engeli yok; maliyet anlamsal riskte (pilot sıfırlar —
özellikle `item_flags = 0` tip bitisiz, `meshes = []`), onu I1 söyleyecek. Desen factions v2 ile
aynı olduğundan items dolgusu da derleme tarafında çalışmalı (troops/scripts/menus'un 404+ ayrı
`itm_` referansının hepsi tanımlı olur); Tur 8 uygulaması öncesi tek açık nokta, kullanıcının
kendi `new item` kaydı dolgu kaydıyla çakışırsa `SeedPlan::without`'ın dolgu kayıtlarını da
kaldırdığının doğrulanması (skills dolgularında aynı soru var, orada da pinlenmeli).

**Items dolgusu uygulandı (Tur8-T29):** 620 konum token pilotuyla tohumlandı
(`[token, token, [], 0, 0, 0, 0, 0]`; tokenlar `kit-meta/core/items_atlas_tokens.txt`).
Kitin kendi yinelediği 15 tokenın (tutorial seti 128–141, voulge) ikinci kopyaları `_2` ekiyle
tohumlanıyor — konumlar korunuyor, seed id'leri tekil kalıyor (`patches()` yinelenen id'yi
reddediyor). `SeedPlan::without`'ın dolgu kayıtlarını da (table,id) ile kaldırdığı pin testiyle
kilitli. Tam duman derlemesi yeşil. Oyun içi anlamı I1 bekler.

**Troops dolgusu uygulandı (Tur9-T33):** bağımlılık sırasında items'tan sonra gelen tablo —
1072 konumun tamamı token pilotuyla tohumlandı
(`[token, token, token, 0, 0, 0, 0, [], 0, 0, 0, 0]`; faction pilotu 0 = `fac_no_faction`,
factions dolgusunda tanımlı; tokenlar `kit-meta/core/troops_atlas_tokens.txt`, hepsi tekil).
Tam duman derlemesi yeşil ve `kit_identity` beş projede de aynen yeşil (tohumlar yalnız boş
tabana uygulanıyor). Oyun içi anlamı (seviye 0 askerler) I1 bekler.

**Parties dolgusu uygulandı (Tur10-T37):** 240 konum token pilotuyla tohumlandı
(`[token, token, 0, 0, 0, 0, 0, 0, 0, (0, 0), []]`; tokenlar
`kit-meta/core/parties_atlas_tokens.txt`). Duman derlemesi yeşil, `kit_identity` aynen yeşil.

**Party_templates dolgusu uygulandı (Tur10-T38):** 63 konum token pilotuyla tohumlandı
(`[token, token, 0, 0, 0, 0, []]`; tokenlar `kit-meta/core/party_templates_atlas_tokens.txt`).
Duman derlemesi yeşil, `kit_identity` aynen yeşil. Boş tabanda artık şu tablolar tohumlu:
strings, skills, factions, items, troops, parties, party_templates (+ hook scriptleri);
kalanlar (menus, mission_templates, scenes…) Native tabanlı, sıralama bağımlılıkla sürüyor.

**Menus dolgusu uygulandı (Tur12-Q2):** 217 konum token pilotuyla tohumlandı
(`[token, 0, token, "none", [], []]`; var adı `game_menus` — ilk denemede yanlış
`menus` adıyla validate hatası ölçüldü, düzeltildi). Duman + gerçek kit_identity yeşil.

**Mission_templates dolgusu uygulandı (Tur12-Q3):** 50 konum token pilotuyla tohumlandı
(`[token, 0, 0, token, [], []]`; tokenlar `kit-meta/core/mission_templates_atlas_tokens.txt`).
Duman + gerçek kit_identity yeşil. Boş tabanda tohumlanan tablo sayısı 9'a çıktı
(+ hook scriptleri); kalan Native tabanlılar: scenes, dialogs, presentations, sounds,
meshes vb. (27 tablonun kalanı — Tur 13'te bağımlılık sırasıyla).

**Scenes dolgusu uygulandı (Tur13-R1):** 554 konum token pilotuyla tohumlandı
(`[token, 0, "none", "none", (0, 0), (0, 0), 0, token, [], []]`; tokenlar
`kit-meta/core/scenes_atlas_tokens.txt`). Duman + gerçek kit_identity yeşil.
Tohumlanan tablo sayısı 10 (2.891 konum).

**Presentations dolgusu uygulandı (Tur13-R3):** 49 konum token pilotuyla tohumlandı
(`[token, 0, 0, []]`; tokenlar `kit-meta/core/presentations_atlas_tokens.txt`).
Tablo sayısı 11 (2.940 konum). Duman + gerçek kit_identity yeşil.

**Animations dolgusu uygulandı (Tur16-V1):** `fill = "kit"` istisnası emekli — 670 konum
token pilotuyla tohumlandı (`[token, 0, 0, [0, token, 0, 0, 0]]`; kit'in sekans elemanları
en az 5 alan ister, boş liste IndexError — ölçüldü ve pilot düzeltildi). Duman + gerçek
kit_identity yeşil. Tohumlanan tablo sayısı 24 (5.897 konum).

**Kalan basit tablolar toplu uygulandı (Tur14-S1):** sounds 200, meshes 555, scene_props
1.046, map_icons 189, particle_systems 60, tableau_materials 55, music 74, quests 91,
info_pages 6, skins 2, postfx_params 9 — toplam 2.287 konum tek dilimde bağlandı (tokenlar
`kit-meta/core/<tablo>_atlas_tokens.txt`). Duman koşusu üç kit katılığını yakaladı:
postfx shader listeleri 4'er sayı ister, particle emit_box/velocity üçlü ister, skins
blood alanları sayı ister — pilotlar kit'in beklediği biçimde düzeltildi, duman yeşil.
Tohumlanan tablo sayısı **22** (5.227 konum); kalanlar: dialogs (tasarım §4), scripts
(hook seed'leri var), simple_triggers/triggers, animations (`fill = "kit"` istisnası).

**Dialogs fizibilitesi (Tur13-R2, ölçüm 2026-12-11 — uygulama yok):** dialogs kayıt tablosu
değil, 2.773 satırlık bir durum-makinesi listesidir: her satır `[partner_flags,
starting_state, conditions, text, ending_state, consequences]` (6 alan, hepsi 6'lı;
1346 farklı başlangıç durumu, ilk satır partneri 4095=anyone olan 'start' durumu).
Diğer tablolardaki gibi "token pilotu" doldurma burada **birebir uygulanamaz**:
(1) satırların id alanı yok — tohum yolu (`SeedRecord` + `add_entry` isim denetimi)
satır başına anahtar üretemez; (2) pilot satırların koşulsuz olması konuşma akışını
değiştirir (ilk eşleşen satır her zaman pilot olur); (3) kullanıcı `talk`/`reply`
satırları durum bazlı `insert_before_state` ile ekleniyor — durumlar Native
listesinde yoksa kit reddediyor (showcase dolu deneyi, ölçüldü).
Öneri: **şimdilik Native dialogs'ta kal** (boş tabanda da kullanıcı satırları mevcut
Native durumlarına ekleniyor, akış çalışıyor). Gerçek yol: satır-atlayarak ekleyen
özel bir dialogs tohum yolu (atlas (partner, başlangıç, bitiş) üçlülerini konum
sırasıyla koruyup metni pilot yapan ~221 KB'lık literal üretir — ölçüldü) + I1 riski
(pilot metinli, koşulsuz konuşmalar). Bu Tur 14+ dilimi; önce B seçeneği (Native'de
kal) ile flagship diyalogları ilerletilir.

**Satır-yolu prototip ölçümü (Tur14-S3):** kırılma noktası bulundu — pilot satır
`(4095, "start", [], "line_0", "close_window", [])` kit'in `uw_runtime.add_entry`'sine
verildiğinde `AttributeError: 'int' object has no attribute 'replace'` (runtime, girişin
ilk alanını metin anahtarı sanıyor; diyalogda ilk alan partner bayraklarıdır). Ayrıca
kullanıcı diyalog satırları kayıtlardan değil `insert_before_state` NativeEdit'lerinden
ekleniyor. Yani satır doldurma = runtime'da dialogs'a özel düz-ekleme yolu + emit'te
liste-başlatma bağlaması gerektirir; tek desen değişikliği yetmez. Tur 15 kararı:
ya runtime'a dialogs dalı, ya emit'in dialogs listesini tohum literalinden basması.

**Dialogs satır dolgusu uygulandı (Tur15-U1):** runtime yolu seçildi — `extend()`'e
isimsiz (ilk alanı metin olmayan) giriş dalı eklendi (isim denetimi yalnız metin
girişlerde); 2.773 satır (partner/bağlangıç/bitiş üçlüleri atlas'tan,
`kit-meta/core/dialogs_atlas_lines.txt`) pilot metinle tohumlandı. Kit'in
`process_dialogs`'ı pilot listeyi kabul etti (duman yeşil); runtime özeti 5 projede
de değiştiği için digest'ler fark okunarak bless'lendi. Oyun içi anlamı I1 bekler
(pilot satırlar koşulsuz olduğundan konuşmalar Native sırasını izler).

**Boş tabanda kullanıcı diyalogları doğrulandı (Tur18-X1):** boş tabanlı geçici projede
`talk start -> lord_start "Merhaba yolcu."` satırı, pilotların önüne (liste başı)
ekleniyor — üretilen modül Python 2.7 ile çalıştırılıp ilk satırların sırası ölçüldü:
kullanıcı satırı 0. sırada, pilot `line_0` arkasında. Yani U1 sonrası kullanıcı
diyalogları pilotların üstüne yazılabiliyor (dosyadaki görünümü yanıltıcı: ekleme
çağrısı dosya sonunda ama runtime listenin başına yerleştiriyor).

**Tetik tabloları fizibilitesi (Tur15-U3, ölçüm 2026-12-11):** simple_triggers 110 giriş
`[interval, ops]`, triggers 25 giriş `[interval, delay, rearm, conditions, consequences]`
— ikisi de isimsiz/indeksli, U1'deki runtime dalıyla teknik olarak doldurulabilir
(ilk alanlar sayı, metin değil). Ama anlamsal risk dialogs'tan yüksek: Native tetikleri
kampanya/misyon tiklerini taşır; boş pilot = ölü tikler (ekonomi/hava saati kalbi).
Karar: **şimdilik Native'de kal** (U1 deseni hazır; I1 benzeri oyun deneyi tasarlanmadan
tetik pilotu bağlanmamalı). Ölçü: satır-atlamalı pilot literal ~3 KB; engel boyut değil,
davranış.

## 4b. Kalan tablo envanteri (Tur19-Y1, 2026-12-11 ölçümü)

Atlas'ın 27 tablosunun boş tabandaki durumu (tohumlanan konum sayıları atlas'tan sayıldı):

| Tablo | Durum | Konum |
|---|---|---:|
| strings | tohumlu (Tur2) | 4 |
| skills | tohumlu (Tur2) | 37 |
| factions | tohumlu (Tur7) | 34 |
| items | tohumlu (Tur8) | 620 |
| troops | tohumlu (Tur9) | 1.072 |
| parties | tohumlu (Tur10) | 240 |
| party_templates | tohumlu (Tur10) | 63 |
| menus | tohumlu (Tur12) | 217 |
| mission_templates | tohumlu (Tur12) | 50 |
| scenes | tohumlu (Tur13) | 554 |
| presentations | tohumlu (Tur13) | 49 |
| dialogs | satır dolgusu (Tur15) | 2.773 |
| animations | tohumlu (Tur16, istisna emekli) | 670 |
| sounds | tohumlu (Tur14) | 200 |
| meshes | tohumlu (Tur14) | 555 |
| scene_props | tohumlu (Tur14) | 1.046 |
| map_icons | tohumlu (Tur14) | 189 |
| particle_systems | tohumlu (Tur14) | 60 |
| tableau_materials | tohumlu (Tur14) | 55 |
| music | tohumlu (Tur14) | 74 |
| quests | tohumlu (Tur14) | 91 |
| info_pages | tohumlu (Tur14) | 6 |
| skins | tohumlu (Tur14) | 2 |
| postfx_params | tohumlu (Tur14) | 9 |
| scripts | hook seed'leri (boş gövdeler, Tur2) | — |
| simple_triggers | **Native'de kal** (Tur15-U3 kararı) | 110 |
| triggers | **Native'de kal** (Tur15-U3 kararı) | 25 |

Toplam tohumlu: 24 kayıt tablosu + scripts hook seed'leri (8.670 konum); Native'de kalan
yalnız tetik tabloları. Animations'ın eski `fill = "kit"` istisnası Tur16-V1'de emekli oldu.

## 5. Meclis karar soruları

1. Yer-tutucu değerleri kim seçer, hangi kanıtla? (kit'in kendi varsayılanları mı,
   oyun deneyi mi, ikisi mi?)
2. Menus/mission_templates için operations/triggers gibi alanlara boş liste mi yazılır,
   yoksa motorun beklediği asgari iskelet şablon mu?
3. Skills arasındaki boş konumlar kullanıcı kayıtlarıyla dolmazsa (kullanıcı hiç skill
   tanımlamazsa) motor ne okur — I1 deneyi bunu cevaplamadan 22 kayıt tohumlanabilir mi?
4. Items'da 17 mi 125 mi sınır kararının (iki çelişkili kit işareti) boş tabana etkisi var mı?
5. Animations `fill = "kit"` istisnası kalıyor mu, yoksa o da yer-tutucuya mı döner?
