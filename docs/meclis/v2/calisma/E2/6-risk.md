# E2-6 — Risk ve veri kaybı (şeytanın avukatı)

> Module System = Assembly, UW = Python. Derleyiciye mekanik kelime yok; motor kelimeleri kitten. Bu koltuk yeni yapı
> önermez, önerilecek her yapının **kayda, Native'e ve sahibinin güvenine** ne yapacağını sorar.

## 1. Tez

UW v1 "derlenirse doğrudur" duygusunu ancak **görünmez belleği derleyici sahiplenirse** hak eder: slot, yazmaç, global
ve kayıt sırası modcunun hiç görmediği ama kayda yazılan şeylerdir. Benim bakışımdan en önemli üç şey:
1. **Kayıt uyumu bir sözleşmedir, şans değil:** her kalıcı numara (slot, global, kayıt sırası, `wait` adımı) bir `.lock`
   satırıdır; kilitsiz kalıcı numara üreten yapı v1'e girmez.
2. **Native ile ortak bellek ölçülür, tahmin edilmez:** "kitin en büyük sabitinin üstü boştur" varsayımı YANLIŞ çıktı (§1a).
3. **"Yeşil test" ile "oyunda doğru" arasına bir ölçü katmanı:** kapsam sayısı tek rakam olarak yazılmaz; oyunda
   kanıtlanmamış motor davranışı `[DENEY]` etiketini taşır ve derleyici onu bilir.

### 1a. Bu koltuğun bulduğu yeni kanıt (başkana: ikisi de bugün canlı hata)

- **K1 — Liste ve asker alanı slotları Native'in ilişki dizisiyle çakışıyor (kayıt verisi bozuluyor).**
  `Module_system 1.171/module_constants.py:953` `slot_troop_relations_begin = 0` ("relations between troops" dizisi);
  `module_scripts.py:40387-40391` `troop_set_slot(troop1, troop2_id + 0, ilişki)`: slot numarası = diğer askerin id'si.
  `module_dialogs.py:1132,1139,5970` bunu `"trp_player"` ile çağırıyor. UW listelerini **kitin ilk askerine** (`trp_player`,
  `lower/mod.rs:812-823`) "en büyük `slot_troop_*` (161) + 1"den koyuyor (`lower/mod.rs:536-543`). `examples/alex/slots.lock`
  `[troop]`: `uwlist_*` 162..253. `target/uw-build/alex/staging/ID_troops.py`: `trp_npc1 = 194`, `trp_kingdom_1_lord = 210`,
  `trp_knight_1_1 = 216`, son asker 1074. Yani oyuncu yoldaşla (194-209) konuşup ilişki değişince Native
  `uwlist_sheet_cells` (190-206) içine yazar; UW listeye yazınca oyuncunun lord/yoldaş ilişkisi bozulur — **ve kayda
  gider.** Aynı şey her `var troop.x` alanı için lordlar arası ilişkide geçerli (alan ≥162, lord id'leri 210+).
  Testler yeşil (numara kararlılığını ölçüyorlar), oyunda sessiz veri bozulması. Olasılık: kesin (ilk ilişki değişiminde).
- **K2 — Metin yazmacı havuzu (`s60..s67`, `lower/mod.rs:455,3075`) Native'in oyuncu hitabıyla çakışıyor.** Kit yalnız
  `s0..s67` adlandırıyor (`header_common.py:494`); Native `s60-67`'yi 188 satırda kullanıyor (benim `grep`'im; başkan 182).
  `module_dialogs.py:156,161,208,212,233` hazırlık satırları `s65` = "my Lord/sir" yazar; 74 diyalog metni `{s60..67}`
  gösterir (ör. `:5913` "Yes, {s65}."). `talk` satırlarımız hazırlık satırlarının ARKASINA girer (`uw_runtime.py:191-218`):
  koşulumuzda metin üretirsek sonraki Native satırı yanlış hitap basar. `pos56-63` (UW'nin konum havuzu, `mod.rs:3004-3007`)
  Native'de 33 satır (`module_mission_templates.py:13588,14460…` `pos60`). `reg52-59` Native'de 0 satır: o seçim doğru.

## 2. Dil v1 önerisi (risk süzgecinden)

Her yapı için: sözdizimi · derleyicinin ürettiği · P0 · turnusol · **kayda etkisi**.

**2.1 Depolama tek kuraldan (bütün listeler, metinler, `class`'lar için).**
```uw
var log: list[32] of text      # özellik deposu
class Camp { var gold; var name: text; var leader: troop }
var camps: list[16] of Camp
```
Üretilen: her **alan ayrı sütun** (struct-of-arrays) = UW'nin kendi gizli deposu askerinde (`new troop uwstore_<n>`,
`tf_hero|tf_inactive`, kitin `temp_array_*` kalıbı `module_troops.py:1789`) **slot 0'dan** kilitli bir blok.
`trp_player` ve gerçek nesneler depo olmaz. P0: tek bellek kuralı her şeyi kapsatır. Turnusol: geçer (genel bellek).
Kayıt: alan eklemek yeni sütun = hiçbir şey kaymaz; satır-dizisi (stride) düzeni REDDEDİLİR, çünkü alan eklemek her
örneğin tabanını kaydırır. Gerçek nesne alanları (`var troop.x`) için taban = `max(kit slot sabiti, asker sayısı) +
yedek`, kilitlenir; asker sayısı tabanı aşarsa **derleme hatası** ("yeni askerler ilişki dizisine çarpar").

**2.2 Tür modeli.** Metin değişkeni = depo sütununda gizli asker adı (bugünkü `uwtext_*`, `mod.rs:590-606`) ya da
quick-string; metin *ifadesi* yazmaçta yaşar. Konum (`pos`) ayrı tür; konum döndüren getter'ı (`agent.speed`,
`position_no` hedefli) sayıya atamak **tür hatası** (bugün `assign "$uw_main_total", pos56` sessizce derleniyor,
E1/06:74). Demet: `let (x, y) = …` yalnız yerel; kalıcı demet yoktur (kayıt sözleşmesi basit kalsın). Yazmaç havuzu
kitten **ölçülür**: derleyici her Native kaydı için "bu noktadan sonra okunan `sN`/`posN`" kümesini çıkarır ve UW
kodunu Native gövdesine eklerken onları kullanmaz; diyalogda konuşma boyunca canlı `s65/s66` asla. Ölçü yetmezse
sınır kaydet/geri yükle (`str_store_string_reg` ile). P0: genel kural, tabloya özel değil. Turnusol: geçer.

**2.3 `wait` (zamanda akan kod).**
```uw
fn ambush() { ui.message("Sessiz ol…"); wait 3 seconds; spawn_bandits(); wait until enemies == 0; reward() }
```
Üretilen: gövde adımlara bölünür; durum = `$uw_<feat>_<site>_step`, `_due`, taşınan yerel → global (hepsi
`variables.lock`'ta, yalnız büyür). **Her `wait` bölgesine bir kuşak (generation) sabiti** gömülür: derleyici adım
dizisinin parmak izini `waits.lock`'a yazar; parmak izi değişirse kuşak +1. Dağıtıcı devam etmeden önce kayıttaki
kuşağı derlenmiş sabitle karşılaştırır; farklıysa eşyordamı **iptal eder ve günlüğe yazar** (yarıdan yanlış adımda
devam asla). Görev bağlamı `wait`'leri `ti_before_mission_start`'ta sıfırlanır (görev içinde kayıt yok — `[DENEY]`
teyit). Aynı eşyordam ikinci kez başlarsa: varsayılan **derleme zamanı seçimi zorunlu** (`restart`/`ignore`), sessiz
üzerine yazma yok. P0: Python üreteci; turnusol: geçer.

**2.4 Koşullu sistem.** `when <koşul> { on … }` — koşul her olayda okunan bir ifade; etkinlik bayrağı bir global
(kilitli). Kayıt riski düşük; tek risk adlandırma: sistemin bayrak global'i dosya yolundan değil **modül adından**
türetilir, dosya taşımak kaydı bozmaz. `MissionTarget::Named` (`lib.rs:63-66`, üreticisiz) bununla canlanır.

**2.5 Native ezme.**
```uw
override menu.camp { … }            # yerinde değiştir
wrap script.game_start { before { … } after { … } }
disable dialog."lord_talk"#3 expect "a1f3…"   # adsız satır: (durum, sıra) + parmak izi
```
Üretilen: `replace_entry/replace_body/prepend_ops/append_ops` (`uw_runtime.py:105-123`). Kurallar: **liste konumu asla
değişmez** (id = konum); `disable` = boş gövde/koşul `(eq,1,0)`, silme değil. Her hedefin parmak izi `native.lock`'a
(`kit_hash` + kayıt özeti); kit değişip hedef kayarsa **kaynak satırlı derleme hatası** (bugün Py2.7 içinden "uw bug"
diye çıkıyor, E1/05 (c)). Diyalog satırını kaynakta `#n` ile seçmek kırılgandır; `expect` parmak izi zorunlu.

**2.6 Kayıt (record) tanımı** (`like`'sız, 27 tablo): `troop river_guard { … }`. Kayıt sırası **kaynak sırası değil
`[new_<tablo>]` kilidi**; hardwired kayıtlar (kit-meta'dan: `trp_player=0` vb.) yerinde. Kaynaktan silinen kayıt
her tabloda yer tutucu olur (bugün yalnız asker, diğerleri hata: `core_build.rs:278-300`); hata yerine uyarı.

**2.7 Görev şablonu** (`mission_template x { entry 0 … }`): kendisi kayda girmez (görevde kayıt yok), ama id'si
`[new_mission_templates]` kilidinde. Giriş numarası sahnenin giriş noktalarıyla derlemede denetlenir.

**2.8 `game_*` kancaları:** `on game.party_speed_multiplier(p) -> number`. Dönüş kanalı `hooks.toml`'dan; **iki özellik
aynı kancaya değer döndürürse derleme hatası** (sessiz son-yazan-kazanır yok). Kancayı ezmek Native gövdesini
silmez: varsayılan `wrap`'tir.

**2.9 Derleme zamanı (`comptime`, makro):** derleme zamanında üretilen kayıt/slot/global **adı üretim
ifadesinden** gelir (`for i in 0..8 comptime { troop guard_{i} }`), sırası kilitte. Döngü sayısı küçülünce silinen
kayıtlar 2.6 yer tutucu kuralına düşer. Rastgelelik ve `HashMap` sırası yasak: çıktı belirlenimci (VISION değişmezi).
Bugün `uw_emit` sıralıyor (`lib.rs:340`) ama "aynı girdi iki kez → bayt bayt aynı" testi bulamadım: eklenmeli.

**2.10 Döngü kontrolü** (`break`/`continue`/`while`): kayıtsız, yerel. Risk yalnız motorun `try_for_*` içinde erken
çıkışı: derleyici bayrakla üretir; sonsuz `while` görev çerçevesinde oyunu kilitler → her `while` için derleme zamanı
yineleme tavanı uyarısı (kapatılabilir).

**2.11 Modül/ad alanı:** `import sistem.stamina`. Kayda giden her ad (global, slot, tetik) **modül adı + öğe adı**ndan
türer, dosya yolundan değil; `uw rename` kilit satırını da taşır (taşımazsa veri kaybı).

**2.12 Hata modeli:** derleme hatası > uyarı > `[DENEY]` notu. Çalışma zamanı: bilinen kötü durum (`wait` kuşak
farkı, liste dışı yazma) `uw log`'un okuyacağı tek satır günlüğe yazar; sessiz düşme (bugün liste dışı yazma "dropped")
en azından `--debug`'da görünür.

**2.13 Eski ön yüzün (`uw_syntax`) emekliliği:** emeklilikten önce eski ön yüzün ürettiği kilitlerin (`[new_troops]`
ve `mod` dosyalarındaki kayıtlar) yeni ön yüzde **aynı numarayı** aldığını gösteren bir göç testi (E1/10 (c)5: iki sıra
arasında kilit yok). Göç aracı (`uw migrate`) yalnız kilit dosyalarını birleştirir, kaynağı yerinde değiştirmez;
kaynağı değiştiren her araç önce git kayıt noktası alır (VISION :55).

### 2b. Kayıt uyumu sözleşmesi (taslak)

İki ayrı söz: **(S) tek sürüm içinde kayıt asla bozulmaz** (çakışma = derleme hatası, istisnasız);
**(E) eski kayıt yeni sürümde açılır** — VISION :71 "ilk öncelik değil" dediği için **engellemez, söyler**:
her derleme bir "kayıt etkisi" raporu basar; kırıcı değişiklik `KAYIT KIRAR` uyarısıdır, `uw build --save-break-ok`
olmadan kurulum (install) yapılmaz.

| Değişiklik | Eski kayda etkisi | Derleyici |
|---|---|---|
| Alan/liste/global ekle | yok (yeni numara, değer 0) | sessiz |
| Alan/global sil | yok (numara boş kalır, kilitte) | uyarı "kilitte duruyor" |
| Alan/kayıt yeniden adlandır (`uw rename`'siz) | eski değer kaybolur (yeni numara) | **KAYIT KIRAR**; "rename mi demek istedin" |
| Liste büyüt, arkası boş | yok | sessiz |
| Liste büyüt, arkası dolu | — | derleme hatası (bugünkü kural) |
| Liste küçült | fazla elemanlar okunmaz | uyarı |
| Alanın türünü değiştir (sayı→metin, nesne türü) | eski sayı yanlış yorumlanır | **KAYIT KIRAR** |
| `class`'a alan ekle (sütun düzeni) | yok | sessiz |
| Yeni kayıt (asker, eşya…) | yok (sona eklenir) | sessiz |
| Kayıt sil | yer tutucu kalır | uyarı |
| Kayıtları kaynakta yeniden sırala | yok (sıra kilitte) | sessiz |
| Native kaydını `override`/`disable` | id aynı | parmak izi farkı = hata |
| `wait` gövdesini değiştir | bekleyen eşyordam iptal | uyarı "N bekleyen akış iptal olur" |
| Kitin `variables`/`quick_strings` tohumu değişti | Native global numaraları kayar | **KAYIT KIRAR** (`merge_variables` testi yok, E1/10 (c)4) |
| `.lock` dosyası silindi/elle bozuldu | her şey yeniden numaralanır | **derleme hatası**; git'ten geri getirme önerisi |
| Asker sayısı troop-alan tabanını aştı | ilişki dizisi çakışır | derleme hatası (§2.1) |

Kilit ailesi bugün: `slots.lock` (alanlar, listeler, `[new_*]`), `variables.lock`, `quick_strings.lock`. **Koruduğu:**
numara kararlılığı. **Korumadığı:** Native'le çakışma (K1, K2), basit tetik sırası (`core_build.rs:270-277`, kayıtta mı
bilinmiyor), eski/yeni ön yüz sırası, `wait` adımları, ezilen Native kaydının içeriği. v1 eklemeleri: `waits.lock`,
`native.lock`, (deney sonucuna göre) `triggers.lock`. Hepsi TOML, yalnız büyür, test: "yeniden sırala/ekle hiçbir
numarayı oynatmaz" (bugünkü `slots_lock.rs:41-74` kalıbı).

## 3. Yol haritası önerisi

A–O korunsun; sıraya **iki acil durak** girsin:
- **A0 (hemen, bir oturum): K1 ve K2 düzeltmesi.** Depoyu `uwstore_*` gizli askerine taşı; troop-alan tabanını asker
  sayısının üstüne al; metin/konum havuzunu Native canlılık ölçüsüyle seç. Bu, sahibinin bugünkü alex kayıtlarını
  bozar — VISION :71 buna izin veriyor ve **şimdi taşımak, kayıtlar biriktikten sonra taşımaktan ucuz.** Test:
  "UW'nin hiçbir slot/yazmaç ataması kitin yazdığı ya da hesapladığı (`*_begin + id`) aralığa düşmez" — kitten
  otomatik tarama, bütün tablolar.
- **A5'e S1 deneyi:** derle → kaydet → alan + liste + kayıt + `wait` ekle → derle → yükle. Bu yapılana kadar belgelerde
  "kayıtlar çalışıyor" yazılmaz, "numaralar kararlı" yazılır.
Sıra: A (saha) → A0 → B (değerler; B1 metin taşıyıcısı K2 kuralıyla) → C (class sütun düzeniyle) → **D'den önce
`waits.lock` tasarımı** → E (`native.lock` + parmak izi, E2/E6 birlikte) → G (G6 kayıt uyumu G2'den önce deneyle) → H.
Eksik adımlar: (1) her durağın sonunda "kayıt etkisi raporu" altın testi; (2) kapsam belgelerinde dört ayrı rakam
(adlandırılan / lower edilen / altın kanıtlı / oyunda kanıtlı, E1/06 (d)1); (3) belirlenimcilik testi (iki derleme,
bayt karşılaştır); (4) uzun yol haritası her meclisten sonra **açık madde sayısıyla** yeniden kesilir, eski yüzdeler
(F2-F5 yanlış, E1/06 (b)) taşınmaz.

## 4. Riskler ve açık sorular

Ö = olasılık, E = etki (Y/O/D). Durak = önlemin yeri.

| # | Risk | Ö | E | Önlem (somut) | Durak |
|---|---|---|---|---|---|
| R1 | K1 slot çakışması (ilişki dizisi) | kesin | Y (kayıt verisi) | §2.1 depo taşıma + kit tarama testi + oyunda: yoldaşla ilişki değiştir, listeyi oku | A0 |
| R2 | K2 yazmaç çakışması (`s65` hitap, `pos60`) | yüksek | O (görünür yanlış metin) | Native canlılık ölçüsü; test: diyalog durumuna `talk` + metin koşulu, `s65` korunur | A0/B1 |
| R3 | Başka `*_begin + id` dizileri (ör. `slot_town_trade_good_productions_begin = 500`, `module_constants.py:479`); `highest_slot` yalnız `slot_party_*` önekini sayıyor gibi (`mill = 250`, `slot_town_*` en büyük 500) | orta | Y | kit taraması: nesne türü → bütün önekler (town/center/village = party) + `store_add/val_add` ile hesaplanan slotlar | A0 |
| R4 | `wait` kayıtta yanlış adımda devam | orta | Y | kuşak sabiti + `waits.lock`; test: gövde değişince kuşak artar; deney: haritada `wait` bekleyen kayıt | D |
| R5 | Görev içinde kayıt yapılamaz varsayımı yanlış | düşük | O | CHECKUP deneyi (görevde Ctrl+S / çıkışta kaydet) | D |
| R6 | `override` hedefi kit değişince kayar | orta | O | `native.lock` parmak izi, kaynak satırlı hata | E |
| R7 | `disable` liste konumunu siler → id kayar | düşük (kural varsa) | Y | runtime'da silme işlevi hiç olmasın; test: ezme sonrası id listesi = Native | E |
| R8 | Basit tetik sırası kayıtta (zamanlayıcı indeksle) | bilinmiyor | O | deney: tetik ekle/çıkar, eski kayıtta saatlik olaylar; sonuca göre `triggers.lock` | C5 |
| R9 | Eski/yeni ön yüz kayıt sırası farklı | orta | O | göç testi (§2.13) | M5 emeklilik |
| R10 | `merge_variables` kit tohumu değişiminde kayar | düşük | Y | ortada değişen tohumla test (yok, E1/10 (c)4) | B |
| R11 | `uw_runtime.py` kit sürecinde hata → "uw bug" diye çıkar, kaynak satırı yok | yüksek | D | `Patch.origin`'i sarmalayıcı mesajına göm | E |
| R12 | Konum yazmacı sayı gibi kopyalanıyor (`agent.speed`) | kesin | O | tür hatası + kit `position_no` hedefli getter listesi; deney: hız gerçekten konum mu | B2 |
| R13 | "Kapsam %95,6" yanıltıcı → yanlış öncelik | kesin | O | dört rakam kuralı; DEVIR/ROADMAP'te tek rakam testi (`docs_map` benzeri) | şimdi |
| R14 | Kaynak dosya kaybı (`uw rename`, göç, dökücü G2 üzerine yazar) | orta | Y | her yazan araç önce git kayıt noktası; dökücü yalnız boş klasöre yazar; testler var olan dosyayı ezmediğini gösterir | G/her |
| R15 | `.lock` dosyası kaybolur/commit edilmez | orta | Y | lock yoksa ama `staging` önceki derlemeyi gösteriyorsa **hata** (sessizce sıfırdan numaralama yok) | A0 |
| R16 | Belirlenimsizlik (sıra, zaman damgası) | düşük | O | iki-derleme bayt testi | şimdi |
| R17 | Sahibinin deney hızı darboğazı (sınav oyunda 1/11) | kesin | Y (proje) | deneyleri tek sıralı sayfada topla (A5.1), her deney ≤5 dk ve tek gözlem; `uw run --scene` (VISION :54) önce | A |
| R18 | Uzun yol haritası eskir, aynı iş iki kez planlanır | yüksek | O | her meclis sonunda açık madde sayımı, eski yüzdeler silinir | her |
| R19 | Kota: büyük tasarım turları kodu geciktirir | yüksek | O | A0 gibi kanıtı hazır işler meclis beklemeden yapılır | şimdi |

Açık sorular (deneyle kapanır): motor `s68+` kabul ediyor mu (kit adlandırmıyor; Warband'ın gerçek yazmaç sayısı
`[DENEY]`); slot numarası üst sınırı ve büyük slot kayda giriyor mu (`troop_set_slot x 5000`); quick-string kayıtta mı
(KNOWLEDGE :23 `[DENEY]`); "kayıt yüklendi" olayı var mı (yoksa kuşak denetimi dağıtıcıda kalır — öneri buna göre
tasarlandı).

## 5. Kırmızı çizgilerim

1. **Native'le paylaşılan belleğe ölçmeden yazan hiçbir yapı v1'e girmez** (K1/K2 düzelmeden yeni depolama yapısı
   — `class`, `list of text`, `wait` yerelleri — eklenmez).
2. **Kalıcı numara üreten ama kilitlenmeyen yapı yok;** `.lock` kaybı sessiz yeniden numaralama ile karşılanmaz.
3. **Native kaydı listeden silinmez, yarı yolda kalan akış yanlış adımdan devam etmez** — her iki durumda derleyici ya
   durur ya iptal edip söyler; "derlendi ama oyunda bozuk" sessizliği kabul edilmez.
