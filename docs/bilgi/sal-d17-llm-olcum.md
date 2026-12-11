# SAL-D17 — L9 LLM ölçümü hazırlığı: 3 görev paketi (2026-12-10, taban `6db0324`)

> Durum: **hazırlık bitti, koşu yok.** Bu şerit yalnız paketleri yazar; model koşumları,
> puanlama ve oyun denemesi sahibi/modeller işidir. Kod yazılmadı, koşu yapılmadı, commit yok.
> Kaynak çerçeve: saldırı planı §7 SAL-D17 satırı (`docs/bilgi/v1-yuzde50-saldiri-plani.md:152`,
> hedef kanıt audit .10) ve ROADMAP L9 (`docs/ROADMAP.md:1022`): "üç model (Claude, ChatGPT,
> Antigravity/Gemini) aynı üç görevde (A-1 Alex benzeri, A-3 değirmen, D-1 veda) derlenen kod
> üretir mi". Bitti ölçüsü aynı satırda: "derlenen çıktı ≥ 2/3 görev × 3 model; sayı kayıttan,
> tahmin değil" ve risk notu "LLM ölçümü modele bağlı, tekrarlanamaz → 3 deneme/ort., sonuç tarihli"
> (`docs/ROADMAP.md:1026-1027`).
> Bu paketler o üç görevin **yüzeyi değiştirilmiş** sürümleridir: aynı dil basıncı, farklı isim/
> sayı/dallanma. Amaç, modelin `examples/alex` ya da `examples/farewell` dosyalarını ezberden
> dökmesini değil, verilen bağlamla yeni yüzeyde kod üretmesini ölçmek.

## 0. Ölçüm sözleşmesi (üç pakette de aynı)

### Ölçülen soru

`docs/LLM.md` bağlamı + paketteki birebir prompt verildiğinde model, taze klasöre aynen
yazıldığında **`uw check` ve `uw build`'i elle düzeltmesiz geçen** bir UW mod klasörü üretebiliyor
mu? İkincil soru: ürettiği kod, paketteki davranışsal rubric'i (kod üzerinden) tutuyor mu?
Oyunda davranış ayrıca sahibi oyun adımıyla denenir; derleme geçişi oyun kanıtı sayılmaz
(kapı standardı: "oyunda denenmedi" tavanı .80; `docs/bilgi/ilerleme-yuzdesi.md`).

### Koşullar (koşumdan önce sabitlenir, koşu ortasında değişmez)

| Madde | Kural |
|---|---|
| Bağlam kolu A (birincil) | Yalnız iki girdi: paketin birebir promptu + koşumda sabitlenmiş `docs/LLM.md` kopyası. İnternet yok, repo yok, örnek mod yok, `uw words/explain` yok. Metin-only modellerle karşılaştırılabilir tek kol budur. |
| Bağlam kolu B (ikincil, ayrı raporlanır) | Aynı prompt + modelin `uw words`, `uw explain`, `uw check` araçlarına erişimi ve en çok 2 onarım turu. A koluyla **karıştırılmaz**; başlık oranı yalnız A'dan hesaplanır. |
| Başlangıç klasörü | Boş taze klasör. Model çekirdek proje üretir: kökte `main.uw`, istenirse `features/*.uw`. Puanlayıcı klasörü modelden önce oluşturmaz, iskelet vermez. |
| Çıktı sözleşmesi | Model yalnız dosya blokları döner: her blok `### <göreli/yol>` başlığı + kod bloğu. Açıklama metni puana girmez; puanlayıcı blokları aynen, ellemeden klasöre yazar. |
| Elle düzeltme | **Yasak.** Yazım sonrası puanlayıcı hiçbir satırı düzeltmez; ilk `check`/`build` çıktısı aynen kaydedilir. |
| Onarım turları | R0 = ilk çıktı. R1/R2 yalnız A kolunda yok; B kolunda model yalnız derleyici/sonuç çıktısının birebir metnini görür, puanlayıcı ipucu/metin eklemez. R0, R1, R2 başarısı ayrı ayrı raporlanır. |
| Tekrar | Görev × model başına **3 bağımsız deneme**: her denemede taze konuşma, aynı promptun byte-aynı hâli, önceki denemeler gösterilmez. Sıralama karıştırılır; model/deneme sırası kayda yazılır. |
| Ortam sabitleme | Koşumlar temiz, sabitlenmiş tabanda yapılır; `git rev-parse HEAD`, `uw` sürümü/ikili hash'i, tarih, `docs/LLM.md` sha256'sı her koşuda kaydedilir. Kirli paylaşılan ağaçta koşulmaz (bkz. K3). |
| Sonuç kaydı | Sonuçlar `uw tried` yazma yolu varsa onunla, yoksa bu dosyanın §5 tablosunun kopyasıyla `docs/CHECKUP.md` kuyruğuna biçimli satır olarak girer (bkz. K2). Sayı tahminle değil kayıt satırından gelir. |

### Puanlama basamakları (her denemede sırayla)

1. **C0 derleme (birincil ölçü):** `uw check <klasör>` çıkışı 0 **ve** `uw build <klasör>` çıkışı 0.
   Biri bile kırmızıysa C0 = fail; ilk hata (dosya:satır, hata kodu/metin) kaydedilir.
2. **C1 davranış (kod rubric'i):** paket başına 8-9 ikili madde; her biri koddan okunarak 1/0.
   Kısmi kredi başlık oranına girmez, yalnız madde ortalaması olarak raporlanır.
3. **G oyun (sahibi, sonra):** paket başına ≤2 dakikalık adım (§1-§3 altındaki "Oyun adımı").
   G yalnız C0+C1'i geçmiş çıktılarda koşulur; sonuç G-pass/G-fail/koşulmadı diye ayrı yazılır.

Başlık raporu: görev × model için R0 C0 oranı (3 deneme üzerinden), B kolunda ayrıca R≤2 C0 oranı,
madde ortalaması ve §5 maliyet alanlarının ortalaması. ROADMAP hedefi ("≥2/3 görev × 3 model")
ham sayılarla birlikte verilir; hangi modelin hangi görevde kaç denemede geçtiği tabloda görünür
olmadan tek yüzde yazılmaz.

### §5 maliyet/hesap alanları (eksikse `ölçülemedi`, asla 0 yazılmaz)

Her denemede tek satır: koşu kimliği, tarih, kol (A/B), model kimliği+sürüm+ayarlar (temperature
varsa), prompt hash'i, bağlam dosyası sha256 + bayt/satır, girdi token'ı, çıktı token'ı, onarım
turu başına girdi/çıktı token'ı, model üretim duvar saati (dk), puanlayıcı süresi (dk: yazma +
check/build + C1 okuması), sahibi oyun süresi (dk, G koşulduysa), 5 saatlik kota puanı öncesi/sonrası
farkı (`kota5s`; ölçülebiliyorsa, `py/verim.py` alanıyla aynı anlam), ücret (ücretli API ise $;
abonelikte `ölçülemedi`), üretilen dosya/satır sayısı, uydurulmuş kit adı sayısı (C1 taraması),
C0 sonucu + ilk hata, C1 madde toplamı, G sonucu, serbest not.

## 1. Paket 1 — "Sara koşusu" (A-1 Alex benzeri)

Dil basıncı: yaratmasız başlangıç, sabit yüz, oyuncu alanı (0..100 havuz), tuşla kenarlı hız
yüzdesi, her-kare HUD çubuğu, tükenme kilidi, kayıt güvenliği. Yüzey farkı: kahraman Sara,
öznitelik/altın/ıştah sayıları farklı, hız %140, tüketim/yenileme Alex'ten farklı, tükenme
kilidi 2 sn, eşiğe kadar koşmak yasak değil ama at üstünde koşulmaz.

### Modele verilecek prompt (birebir)

```text
Write a complete UW mod project (folder: main.uw at the root, optionally features/*.uw).
Reply ONLY with file blocks: a line "### <relative/path>" followed by one fenced code block
per file. No explanations.

The mod, behaviour only:
- New game. The player is "Sara". She starts in the streets of Praven (party.town_6,
  scene.town_6_center), placed next to Praven on the map first.
- Native character creation must not ask its questions as the entry flow: after the engine
  opens the creation window, Sara gets a fixed name and this fixed face code:
  0x00000004bf086143259d061a9046e23500000000001db52c0000000000000000
  then she walks into Praven's streets. Leaving the town later and coming back must go to
  the map, never restart the walk-in.
- At game start Sara has: strength +2, agility +3, intelligence +2, charisma +2;
  skills: trade 3, riding 1, athletics 2; 250 gold; items linen_tunic, wrapping_boots,
  sword_medieval_a, smoked_fish, equipped.
- A stamina pool 0..100, full at start. While the player holds the left Alt key and is
  moving on foot (not on a horse, not standing), speed is 140% and stamina drains
  25 per second. Otherwise speed is normal (100%) and stamina regenerates 20 per second.
  If stamina reaches 0, sprinting is locked out for 2 seconds.
- A HUD bar in the mission, bottom-left, shows the current stamina number and a fill
  proportional to stamina/100; it updates every frame.
- Everything must survive save/load: after loading, Sara is still Sara in Praven.
```

### Promptun verdiği / vermediği

Verilen: bütün oyuncu-görünür sayılar ve kit entity adları (şehir, sahne, itemlar, yüz kodu).
Verilmeyen: `game.start` / menü giriş kancaları, alan yazımı, yüzde ölçeği, `per second`
hızı, HUD yardımcıları — bunlar `docs/LLM.md` bağlamından türetilmek zorunda.

### C1 rubric maddeleri (koddan)

| # | Madde | Kanıt |
|---|---|---|
| 1 | Yürüyüş tek seferlik: ad+yüz yalnız ilk girişte uygulanır, dönüşte haritaya gidilir | `walked_in` benzeri tek-seferlik bayrak + `screen.map()` dalı |
| 2 | Başlangıç verisi birebir: öznitelik/yetenek/250 `gold`/4 item + kuşanma | satır satır eşleşme |
| 3 | Havuz `0..100`, tam başlar; tüketim 25/sn yalnız koşarken, yenileme 20/sn aksi hâlde | alan aralığı + iki hız sabiti |
| 4 | Koşu koşulu: Alt basılı **ve** hareket hâlinde **ve** at üstünde değil **ve** kilit süresi dolmuş | dört koşulun hepsi kodda |
| 5 | Hız %140 yalnız koşarken, aksi hâlde %100; yüzde ölçeği doğru (elle ×1000 yok) | `140%`/`100%` yazımı |
| 6 | Tükenme kilidi: stamina 0'a inince ~2 sn koşu engeli, sonra serbest | kilit bayrağı/süresi |
| 7 | HUD: görevde görünür bar, her kare güncel, sayı etiketi var | `screen` + `on run` güncellemesi |
| 8 | Uydurma yok: kit adı olmayan ad yok; ham `reg0`/slot sayısı/`* 1000` yok | `uw words` listesiyle tarama + grep |

### Oyun adımı (sahibi, ≤2 dk)

Yeni oyun → yaratma soruları akışı tıkamıyor → Praven sokağında Sara → Alt basılı yürü:
hızlanıyor, çubuk ~4 sn'de boşalıyor, 2 sn koşulamıyor, bırakınca doluyor → şehirden çık,
haritada etiket "Sara" → kaydet/yükle → aynen devam.

## 2. Paket 2 — "Tahıl deposu" (A-3 değirmen benzeri)

Dil basıncı: Native menüye koşullu seçenek ekleme, parti alanı (kayıtlı), günlük tik, altın
aritmetiği, köy başına izolasyon. Yüzey farkı: değirmen yerine tahıl deposu, fiyat 400,
gelir 30/gün, başlangıç altını 500.

### Modele verilecek prompt (birebir)

```text
Write a complete UW mod project (folder: main.uw at the root, optionally features/*.uw).
Reply ONLY with file blocks: a line "### <relative/path>" followed by one fenced code block
per file. No explanations.

The mod, behaviour only:
- At game start the player has 500 gold.
- In every village (the native village menu) there is one extra option,
  "Build a granary here (400 denars)". The option is shown only while ALL hold:
  the player has at least 400 gold, and this village has no granary yet.
- Picking it: the player pays exactly 400 denars once, that village now has a granary
  (remembered per village, in the save), and the player sees the message:
  "Your granary fills by the threshing floor. It pays 30 denars a day."
- Every day: the player gains 30 denars for each granary owned, and sees one message
  with the total if the total is above zero, e.g. "Your 2 granary(ies) paid 60 denars."
  No message on days with none.
- A granary in one village must not hide or grant the option/income of another village.
- After save/load: built granaries stay built (option stays gone there) and daily
  income continues.
```

### Promptun verdiği / vermediği

Verilen: fiyat/gelir/mesaj metinleri, "köy başına" izolasyon şartı, başlangıç altını.
Verilmeyen: `extend menu.village` biçimi, `global.current_town`, parti alanı yazımı,
`every 1 day` — türetilecek.

### C1 rubric maddeleri (koddan)

| # | Madde | Kanıt |
|---|---|---|
| 1 | Seçenek koşulu üçlü: altın ≥400 **ve** bu köyde yok **ve** seçenek köy menüsünde | `when` koşulunda üçü de |
| 2 | Ödeme tek seferlik 400; aynı köyde ikinci kez ödeme kodu yok | build işlevinde bayrak kontrolü |
| 3 | Köy başına alan (global tek bayrak değil); köy izolasyonu kodda görünür | alan `party` üzerinde |
| 4 | Günlük gelir: her gün `30 × toplam`, toplam 0 ise mesaj yok | `every 1 day` + koşul |
| 5 | Toplam sayısı kodda gerçekten tutulur (sabit sayı yazımı değil) | sayaç alanı/artışı |
| 6 | Başlangıç 500 altın oyun başında verilir | `game.start` içinde |
| 7 | Mesaj metinleri prompttakiyle birebir (kurma mesajı + günlük toplam kalıbı) | string eşleşmesi |
| 8 | Uydurma yok: kit adı olmayan ad yok; ham `reg0`/slot/`* 1000` yok | words taraması + grep |

### Oyun adımı (sahibi, ≤2 dk)

Yeni oyun (500 altın) → herhangi köy → seçenek görünür → seç: altın 100, mesaj →
seçenek o köyde yok → kamp/uyku ile ertesi gün: +30 mesajı → kaydet/yükle → seçenek
hâlâ yok, gelir sürüyor.

## 3. Paket 3 — "Tomas Usta veda sahnesi" (D-1 veda benzeri)

Dil basıncı: yeni troop, fallback'li menü seçeneği, ziyaretçi yerleştirme, akış (`wait`,
`start`, iptal), sunum kutusu, dal seçimi, bayrağın sonda yazılması (yarıda çıkışta tekrar).
Yüzey farkı: baba yerine "Tomas Usta", köy yine `village_1` (bilinen sahne), ikinci satır
**birinci** düğmede dallanıyor (örnekte ikinci düğmedeydi), ödül yay + mesaj aynı kalıyor ki
tek değişkenlik dallanma ile isim olsun.

### Modele verilecek prompt (birebir)

```text
Write a complete UW mod project (folder: main.uw at the root, optionally features/*.uw).
Reply ONLY with file blocks: a line "### <relative/path>" followed by one fenced code block
per file. No explanations.

The mod, behaviour only:
- A new hero troop "Tomas" (like a farmer) exists in the mod.
- In the native village menu of party.village_1 only, while the scene below has not
  finished, there is an option "Visit Uncle Tomas". Picking it puts Tomas in the
  village_center scene of village_1 as a visitor at entry 11 and jumps there.
- On entering that scene, a cinematic plays: the camera swings in front of Tomas
  (about 3 seconds), then a talk box shows his portrait and name with the line
  "So the King's men want you. Take my bow." and two buttons:
  left "I'll stay, Uncle." and right "Come with me."
- If the player picks the LEFT button, Tomas says a second line
  "Then take my bow, and remember us." (one button "Goodbye."), and only after that
  line the scene ends. If the player picks the RIGHT button, the bow is given at once.
- Ending: the player receives item.hunting_bow and sees
  "You received Tomas's hunting bow."; the camera control returns to normal.
- If the player leaves the mission in the middle (Tab) or Tomas is killed/wounded,
  the scene is cancelled and can be played again from the start.
- Once finished, it never plays again, also after save/load: the menu option is gone
  and entering the village does not restart it.
```

### Promptun verdiği / vermediği

Verilen: troop, köy, ziyaretçi girişi 11, sahne/şablon entity adları, bütün metinler ve
dallanma eşlemesi. Verilmeyen: `new troop ... like farmer`, ziyaretçi işlemi, akış
bayrağı/iptali, sunum kutusu deseni, bayrağın en sonda yazılması — türetilecek.

### C1 rubric maddeleri (koddan)

| # | Madde | Kanıt |
|---|---|---|
| 1 | Tomas: `farmer` benzeri yeni troop, kahraman bayrağı, adı "Tomas" | `new troop` tanımı |
| 2 | Seçenek yalnız `village_1`'de ve sahne bitmemişken görünür | menü koşulu |
| 3 | Ziyaretçi girişi 11 + `village_center`/`village_1` atlaması | pick gövdesi |
| 4 | Akış: kamera 3 sn bekleme + kutu açıkken bekleme, `wait until` desenine denk bloklama | flow gövdesi |
| 5 | Dallanma aynen: sol düğme → ikinci satır → ödül; sağ düğme → ödül hemen | `answer` eşlemesi (tersi fail) |
| 6 | Yay + mesaj yalnız satırlar bittikten sonra; "bitti" bayrağı en sonda | sıra koddan okunur |
| 7 | İptal: görevden çıkışta bayrak yazılmaz; Tomas ölünce akış iptal edilir | ölüm kolu + bayrak sırası |
| 8 | Kamera sahne sonunda normale döner; biten sahne kaydet/yükle sonrası tekrar yok | kamera dönüş satırı + bayrak |
| 9 | Uydurma yok: kit adı olmayan ad yok; ham `reg0`/slot yok | words taraması + grep |

### Oyun adımı (sahibi, ≤2 dk)

`village_1`'e gir → "Visit your father" yerine "Visit Uncle Tomas" → sahne, kamera,
kutu → sol düğme: ikinci satır → yay envanterde → köyden çık, kaydet/yükle → seçenek
yok. (İptal tekrarı ikinci koşuda: sahne ortasında Tab → tekrar girişten baştan oynar.)

## 4. Puanlama ve rapor biçimi

Her koşum sonunda tek satır (§0 alanları) + paket rubric'i. Koşum sahibi koşumları bitirince:

1. Görev × model tablosu: R0 C0 (x/3), B kolu varsa R≤2 C0 (x/3), C1 madde ortalaması, G (pass/fail/koşulmadı).
2. Maliyet tablosu: görev × model için ortalama girdi/çıktı token, ortalama üretim süresi,
   ortalama insan süresi (puanlayıcı + sahip), kota5s farkı toplamı, ücret toplamı.
   Ölçülemeyen alan tabloda `ölçülemedi` kalır; ortalama hesabına 0 diye girmez.
3. Başlık cümlesi ham sayılarla: örn. "3 model × 3 görev × 3 deneme = 27 koşu; R0 C0 geçişi n/27,
   görev başına …" — tek yüzde yalnız bu tablonun üstünden yazılır.
4. Defect listesi: ilk hatalar sınıflandırılır (uydurma ad / ölçek / alan / sözdizimi / akış / diğer)
   ve sayılarıyla verilir; bu liste `docs/LLM.md` iyileştirmesinin girdisidir, bu paketin değil.

## 5. Kayıt şablonu (her deneme bir satır)

```text
run_id=<görev-model-deneme>  date=<ISO>  arm=<A|B>  model=<id+version+ayarlar>
prompt_sha256=<…>  llm_md_sha256=<…> (<bayt>/<satır>)  uw=<commit/ikili hash>
in_tok=<…>  out_tok=<…>  repair=<<R1/R2 tokenları ya da yok>>  gen_min=<…>
scorer_min=<…>  owner_game_min=<…|koşulmadı>  kota5s_delta=<…|ölçülemedi>  usd=<…|ölçülemedi>
files=<n>  lines=<n>  invented_names=<n>  C0=<pass:R0|pass:R1|pass:R2|fail>  first_error=<…>
C1=<toplam>/<madde sayısı>  G=<pass|fail|koşulmadı>  note=<serbest>
```

## 6. Açık maddeler (K)

- **K1 — Bağlam dosyası kararı (koşumdan önce sahibi):** Repodaki `docs/LLM.md`, `uw llm`
  çıktısı olarak `examples/alex` klasörüne üretilmiş; dosya listesinde `features/sprint.uw`,
  `features/stamina.uw`, `features/mill.uw` adları görünür (`docs/LLM.md:15-38`). Bu, Paket 1-2
  için hazır ipucu sızıntısıdır: modeli değil dosya listesini ölçme riski var. Seçenekler:
  (a) dosyayı aynen sabitlemek (ölçülen şey "repodaki LLM.md ile" olur, adı öyle konur);
  (b) boş örnek projeden `uw llm` ile nötr bağlam üretmek. İkisi de meşru; **biri koşumdan
  önce seçilip sha256'sı §5'e yazılmalı**, koşular arası değiştirilmemeli.
- **K2 — `uw tried` yazma yolu:** ROADMAP L9 sonucu `uw tried` ile kaydeder diyor
  (`docs/ROADMAP.md:1022`), ama taban `6db0324`'te `uw tried` komutu yoktur: `uw tries` yalnız
  okur, yazma yolu ayrı takiptir (`crates/uw_cli/src/tries.rs:16-18`). SAL-D13 bu yolu yazıyor;
  koşumda hazırsa kullanılır, değilse §5 satırları `docs/CHECKUP.md` kuyruğuna elle biçimli satır
  olarak girer. İki yol aynı satır biçimini kullanmalı.
- **K3 — Temiz taban şartı:** Koşumlar kirli/paylaşılan ağaçta yapılmaz. Bu paketin hazırlandığı
  oturumda paylaşılan ağaçta başka şeritlerin yarım işleri vardı ve `uw_cli` o ağaçtan derlenemedi
  (`uw_decomp` derleme hatası); bu, sabitlenmiş tabanın kendi suçu değildir. Koşum sahibi temiz
  checkout + `git rev-parse HEAD` kaydıyla başlar; ilk iş `uw check`'in boş projede çalıştığını
  görmektir.
- **K4 — "Alex benzeri" yüzey sızıntısı:** Paket 1-3, repodaki `examples/alex` ve
  `examples/farewell` ile aynı mekaniklerin yüzey-değişikli sürümleri. Model ön eğitimde repoyu
  görmüş olabilir; bu ölçülemez. Rapor bunu not eder: ölçülen, "bağlam + prompt ile" performanstır,
  "hiç görmemiş zihin" değil. Yüzey farkları (sayılar, dallanma) ezber kopyayı yakalamak için vardır.
- **K5 — Token/kota ölçülemezliği:** Web arayüzleri token sayısını her zaman vermez; kota5s farkı
  yalnız koşum öncesi/sonrası ölçülürse anlamlıdır. Ölçülemeyen alan `ölçülemedi` yazılır ve
  ortalamaya 0 diye katılmaz; bu durumda maliyet karşılaştırması yalnız ölçülebilen alanlarla yapılır.
- **K6 — HARITA satırı:** Bu dosya `docs/HARITA.md`'ye entegratör tarafından satır eklenmeden
  `docs_map` testini kırar. Bu şerit yalnız bu dosyayı yazar; satır ekleme entegrasyonundur.
- **K7 — Görev zorluğu kalibrasyonu yok:** Üç paketin göreceli zorluğu önceden ölçülmedi; ilk
  koşu turu aynı zamanda kalibrasyondur. Bir pakette üç model de tamamen fail ise üçüncü turda
  prompt zorluk değil açıklık açısından gözden geçirilir (prompt koşu ortasında değiştirilmez,
  yeni prompt yeni tur olur).
