# Yol haritası: UW v1'e kadar (Büyük Meclis, 2026-11-29)

> **DİKKAT: bu yol haritası Büyük Meclis'in yalnız 1. aşamasıdır.** Sahibinin kararıyla (2026-11-29 gece) kota yenilenince
> çok daha büyük 2. aşama toplanacak ve bu belgeyi çöpe atmadan, kanıta dayanarak çok daha geliştirecek. 2. aşama bitmeden
> A durağına geçilmez. Ayrıntı: `docs/meclis/DEVIR.md` en üst.

Karar ve koltuklar: `docs/meclis/v1/KARAR.md`. Biçim kuralı: `.evrim/otonom/KARARNAMELER.md` > "Yol haritası biçimi".
Bir önceki yol haritası (D0–D9, eski sınav listesi, öneriler): `docs/arsiv/roadmap-2026-11-29.md`.

**v1 nedir?** Sahibinin aklına gelen her şeyi derleyiciye dokunmadan yalnız UW yazarak yapabildiği an (VISION "bitiş
ölçüsü"). Ölçülebilir hâli, O durağının kapısı:

| Ölçü (komuttan) | 2026-11-29 | v1 hedefi |
|---|---|---|
| `uw coverage` ulaşılabilir işlem | 1013/1060 (%95,6) | 1060/1060 (yazılamayan her işlemin nedeni belgeli) |
| `uw view` Native okunurluğu | 9035/85308 (%10,6) | ≥ %95, gidiş-dönüş aynı |
| Sınav listesi (oyunda geçen) | 1/11 | bütün duraklardaki sınavlar (≈50), hepsi oyunda |
| 28 tablo UW'den: yeni / ezme / kapatma | kısmi (`new … like`, `extend menu`, `talk`) | 28/28 |
| Taban | `native` | `native` + `empty` (oyunda) |

## Nasıl okunur (biçim)

- **Durak** = devrimsel, kendi başına değerli bir adım. Harf sırasıyla yapılır; aynı anda **tek etkin durak** (⏵).
- Durum: `[ ]` bekliyor · `[~]` sürüyor · `[x]` bitti (testli **ve** oyunda; yalnız derlenmek bitti değildir) · `[-]` bilerek
  bırakıldı (nedeni yanında).
- **A ve B bağlayıcı ayrıntıdır.** C–O "taslak ayrıntı"dır: sırası gelince **açılış taramasında** (aşağıda) doğrulanır,
  alt adımları yeniden yazılabilir; neden değiştiği PROGRESS'e tek satır.
- Her durakta aynı bölümler: **Amaç** · **Neden şimdi** · **Adımlar** (tasarım / sözdizimi / derleyici / test / belge /
  sınav / kayıt uyumu ayrı ayrı) · **Bağımlılık** · **Bitti ölçüsü** · **Bilerek yapılmayan** · **Tarama notu**.
- Adım kimliği `A3.2` gibidir; commit ve PROGRESS bu kimliği anar.
- **Yeni iş nereye?** Amacına hizmet ettiği en erken açık durağa, adım olarak. Hiçbir durağa uymuyorsa en alttaki
  "Bekleyen havuz"a; havuz her durak sonu taramasında boşaltılır (yerleştirilir ya da `[-]`).

### Durak açılış taraması (her durağın ilk işi, ~1 tur)

1. Önceki durağın taramasından devreden bulguları oku; bu durağa düşenleri adım olarak ekle.
2. Adımları güncel koda göre doğrula (`grep`, `uw coverage`, `uw view`); zaten yapılmış olanı `[x]` yap, eksik olanı ekle.
3. Yeni dil yapısı varsa küçük meclis (mimar + risk): P0 kapsatma sorusu, turnusol ("derleyiciyi yazan bu örneği hiç
   duymasaydı bu yapı yine olur muydu?"), sözdizimi; karar adımın altına tek satır.
4. Sınavları kesinleştir (sahibinin örnekleri öne); her sınavın tuşu oyunun kısayollarıyla çakışmasın.

### Durak sonu taraması (sahibinin kuralı; her durak bunsuz kapanmaz)

1. **Oyun:** durağın bütün sınavları + önceki duraklardan seçilmiş 3 eski sınav (gerileme) tek bir **deney turu sayfasında**
   (`docs/CHECKUP.md`, sırayla, adım adım); sahibi oynar, sonuç yazılır. Geçmeyen sınavın kökü derleyicide aranır.
2. **Kod:** `cargo build --workspace`, `cargo test --workspace`, `cargo clippy` uyarı sayısı; bu durakta değişen her
   `lower/*.rs` dosyasının baştan okunması (ölü yol, sınava özel dal, kitten gelmeyen kelime var mı); `lower_core.rs` bekçisi.
3. **Ölçü:** `uw coverage`, `uw view`, sınav x/N: üç sayı da komut çıktısından, PROGRESS'e.
4. **Kayıt uyumu:** durak başındaki derlemeyle kaydedilmiş bir `.sav` yeni derlemeyle açılır (`slots.lock`, `variables.lock`,
   `quick_strings.lock` yalnız büyüdü mü).
5. **Belge:** `CORE-v0.md` (yeni yapılar), `UW_KILAVUZU.md` (modcu için örnek), CHANGELOG, KNOWLEDGE ([DENEY] sonuçları),
   HARITA, DEVIR; çelişen eski bilgi o an düzeltilir.
6. **Derlem kanıtı:** durağın yapılarıyla 17 moddan en az bir gerçek sistemin UW'de yazılabildiği gösterilir (MADEN M3 dilimi).
7. Bulgular: küçük olan o an düzeltilir; büyük olan sonraki durağa adım; durak `[x]`.

---

## ⏵ A — Saha gerçeği: oyunda görülen her şey çalışsın ya da nedeni bilinsin

**Amaç:** Derlenip oyunda bekleyen her sınav oyunda kapanır; sahibinin bulduğu 5 sorunun kök nedeni bulunur, genel çözümle
giderilir; oyundaki hatayı görmek için araç olur.
**Neden şimdi:** 9 sınav oyunda denenmeden yeni kat çıkmak, kum üstüne bina. Başlangıç akışı VISION'ın ilk "oh be"
ölçüsü ve hâlâ yarım. Yeni dil yapısı bu durakta yok (yalnız hata düzeltmesi ve araç).

**A1 Başlangıç akışı + C ekranında ad (sahibinin 1. ve 5. maddesi; büyük olasılıkla tek kök)**
- [ ] A1.1 Araştırma: 17 modun derleminde `start_game_0`, `start_phase_2`, karakter yaratmasız başlayan modlar ve
      `game_start` sonu; motorun "yaratma bitti" saydığı koşul (C ekranının yaratma kipinden çıkması). Kanıt satırları
      `docs/bilgi/baslangic-akisi.md`'ye [KİT]/[DERLEM] etiketiyle.
- [ ] A1.2 Hipotezler (her biri tek deney, CHECKUP'ta adım adım): (a) menü 0'dan `change_screen_map` + statları
      `game.start`'ta vermek, C ekranı kipi ne olur; (b) motorun yaratma ekranlarını hangi menü/presentation sırası
      tetikliyor; (c) derlemde bulunan yol.
- [ ] A1.3 Sonuç ya genel dil yolu (kitin kelimeleriyle, derleyiciye kelime eklemeden: Alex `main.uw` yeniden yazılır) ya da
      kanıtlı **motor sınırı** (KNOWLEDGE'a [DENEY], VISION bitiş çizgisine not). İkisinde de sahibine sade açıklama.
- [ ] A1.4 Test: `examples/alex` altın derleme testi başlangıç menülerinin ürettiği satırları sabitler.
- [ ] A1.5 Sınav: "Alex" maddesi oyunda (ad, yüz, Praven sokağı, stamina, Alt ile koşma, C ekranında ad sabit).

**A2 Yarış bayrakları yere otursun (2. madde)**
- [ ] A2.1 `race.uw`: bayrak konumu `pos.z_to_ground_level` (kitin adı) ile; derleyici değişmez.
- [ ] A2.2 Ders: kılavuzda "sahnede nesne koyarken yere indir" örneği (konum bölümü).
- [ ] A2.3 Sınav: at yarışı oyunda (bayrak yönü, yere oturma, süre, en iyi beş).

**A3 Değirmen seçeneği görünmüyor (3. madde)**
- [ ] A3.1 Derleyici şüphelisi: menü seçeneği koşulunda `and` + kullanıcı `fn` çağrısı (`has_mill(…) == 0`); üretilen
      `module_game_menus.py` satırlarını oku, `or` hatasıyla aynı aile mi bak. Hatalıysa genel düzeltme + altın test
      (`menu_option_fn_cond`).
- [ ] A3.2 Değilse: `$current_town` köyde dolu mu (Native `village` menüsü nerede atar, `uw explain`), menü seçeneği sınırı
      [HİPOTEZ] (kitin/motorun sınırı; derlemde 21+ seçenekli menü var mı).
- [ ] A3.3 Sınav: bina yapma oyunda (seçenek, altın, ertesi gün gelir, kayıtta kalır).

**A4 Gizlilik her yerde (4. madde): kütüphane gibi yeniden yaz**
- [ ] A4.1 `stealth.uw` → `lib/sight.uw`: `fn sees(watcher: agent, target: agent) -> 0/1` (mesafe, görüş hattı, eğilme);
      düşman = kitin takım kelimeleriyle (`is_ally` değil). Sistem kendiliğinden çalışmaz, çağıranı modcu yazar.
- [ ] A4.2 Kullanım örneği bugünkü dille: yalnız bir görev şablonunda (`mission_template` koşulu) çağrılır. Koşullu sistemin
      dil yapısı C durağında; burada `if` ile.
- [ ] A4.3 Sınav: gizlilik oyunda yalnız seçilen sahnede uyarı veriyor.

**A5 Deney kuyruğunun tamamı (tek deney turu sayfası)**
- [ ] A5.1 CHECKUP'taki bütün [DENEY] maddelerini tek sıralı sayfaya topla: telefon, notlar, kamp, sinematik, VN, dost
      selamı, yeni asker, ağaç, hesap makinesi, Excel, sıralama, envanter, ekran X/Esc, D5 etiket, `area`, `first_meeting`.
      Her madde: tuş, nerede, ne görülmeli, ne yazılmalı.
- [ ] A5.2 Sahibi oynar; her geçmeyen madde için kök neden + düzeltme + altın test (mod koduysa mod kodu).
- [ ] A5.3 Sonuçlar KNOWLEDGE/`docs/bilgi/`'ye [DENEY]; CHECKUP'tan silinir; sınav listesi işaretlenir.

**A6 Oyundaki hatayı görmek (araç dilimi, öne çekildi)**
- [ ] A6.1 `uw log`: Warband'ın `rgl_log.txt`'ini okuyup son oturumun betik hatalarını UW kaynağına (dosya:satır) eşler;
      LLM'e yapıştırılabilir kısa çıktı (VISION hata ayıklama 1. yol).
- [ ] A6.2 `uw build --debug`: menü/diyalog metninin başında UW kimliği (zaten kısmen var: `--debug` CHECKUP maddesi), yeni
      dil için de; oyunda denenir.
- [ ] A6.3 Test: örnek `rgl_log` girdisiyle altın test.

**A7 Qwen denetimi kalanları**
- [ ] A7.1 P4: `kit-meta/aciklama` fiil karşıtlığı testi (`add/remove`, `get/set`, `enable/disable`).
- [ ] A7.2 P5: metin sayı yazmacı ifade başına 52'den (`quick_strings.lock` büyümesi durur); kilit testi.
- [ ] A7.3 P6: `and_or_not`, `if_else_chain` altın testleri çekirdek dilde de; aynı doğruluk tablosu iki ön yüzde.
- [ ] A7.4 `cond_not` çok koşulda `this_or_next` kuralıyla gözden geçir; test.
- [ ] A7.5 `const` süre ifadede (`mission.time + REST`) çalışsın; test.

**Bağımlılık:** yok (ilk durak). **Bitti ölçüsü:** 5 madde çözüldü ya da kanıtlı motor sınırı; A5 sayfasındaki bütün
maddeler oyunda geçti ya da kökü düzeltilip yeniden geçti; `uw log` sahibinin bir gerçek hatasında işe yaradı; testler yeşil.
**Bilerek yapılmayan:** yeni dil yapısı (koşullu sistem, `wait`); krallık sınavı (E).
**Tarama notu:** —

## B — Değerler tamam: metin, fonksiyon, çok çıktı, erken dönüş

**Amaç:** Bir değerin dilde gidebildiği her yer her tür için çalışır: metin her yerde sayı kadar rahat; fonksiyon her türü alır ve
döndürür; birden çok sonuç veren kit işlemleri tek satır.
**Neden şimdi:** Sınavların çoğu metinde takıldı (metin listesi, `fn` metin parametresi). Sonraki her durak (sistem, akış,
Native görünümü) bu değer modelinin üstüne kurulur; Native'in %35'i atama/aritmetik, görünüm de buna dayanır.

**B1 Metin her yerde (D5 dilim 4'ün kalanı)**
- [ ] B1.1 Tasarım: metin değerinin taşıyıcısı (yazmaç havuzu, ömür, iç içe ifade); bellek kuralı `docs/dil/CORE-v0.md` §4.
- [ ] B1.2 `list[N] of text` (nesne alanı ve global); `for s in names`.
- [ ] B1.3 `var troop.nick: text` (nesne alanı metin; kitin `troop_set_name` gibi değil, UW'nin kendi saklaması: `str` slotu
      yok, motorun neyi sağladığı A1.1 gibi araştırılır: quick string + dizin ya da kitin metin kayıtları).
- [ ] B1.4 `fn f(name: text) -> text`; metin `return`.
- [ ] B1.5 Metin işlemleri kitten: uzunluk, alt metin, sayıya çevirme (kitin `str_*` işlemleri adlarıyla), karşılaştırma.
- [ ] B1.6 Testler: her biçim için altın test + gerçek kit derlemesi; `str_clear` boş metin kuralı korunur.
- [ ] B1.7 Belge: CORE-v0 "Text" bölümü, kılavuz örneği.
- [ ] B1.8 Kayıt uyumu: metin alanı kaydedilip yükleniyor mu (A5 deney turuna madde).

**B2 Fonksiyonlar tam**
- [ ] B2.1 Erken `return` (gövdenin ortasından): derleyici dönüş bayrağıyla kalan satırları sarar (TEFTİŞ A.1).
- [ ] B2.2 Parametre türleri: nesne, sayı, metin, konum; tür uyuşmazlığı derleme hatası ("şunu mu demek istedin").
- [ ] B2.3 15 argüman sınırı ve özyineleme denetimi (kitin `call_script` sınırı).
- [ ] B2.4 Konum (`pos`) parametre/sonuç: yazmaç ayırma derleyicide gizli.

**B3 Çok çıktılı kit işlemleri ve tür ipucu**
- [ ] B3.1 `let (x, y) = …` demet ataması: birden fazla hedefe yazan ~25 kit işlemi (TEFTİŞ B.1.4).
- [ ] B3.2 Kit globali/slotu tür ipucu: `global.current_town: party` (nesne mi sayı mı), slot okumada aynı.
- [ ] B3.3 `player.X` önerisi `agent.X` yazmasın (hata mesajı türü doğru söylesin).

**B4 Sınavlar (oyunda)**
- [ ] Kişi kartı: bir lordun adı, unvanı, krallığı, ilişkisi tek ekranda, metin alanları kayıtta kalır.
- [ ] Günlük: her gün olanlar metin listesine eklenir (en son 10), ekranda kaydırılır.
- [ ] Ad üretici: hece listelerinden rastgele ad, yeni askerin adı olur (metin `fn` sonucu).
- [ ] Excel'de metin hücresi ve başlık (eski "Büyük sınav: Excel" burada kapanır: sayı + metin + toplam + kayıt).

**Bağımlılık:** A. **Bitti ölçüsü:** 4 sınav oyunda; `uw view` atama/aritmetik adımı (F'nin ilk adımı) bu değer
modeliyle yazılabilir hâlde; testler yeşil. **Bilerek yapılmayan:** kullanıcı türü (`class`, C).

## C — Modüller ve sistemler: kütüphane gibi dosya, koşullu çalışan sistem, kendi türün

**Amaç:** Modcu kodunu kütüphane gibi düzenler; bir sistem yalnız modcunun söylediği yerde ve kim için çalışır; kendi
türünü (`class`) tanımlar.
**Neden şimdi:** Sahibinin iki notu (import zinciri, koşullu sistemler) ve A4'teki gizlilik dersi. Akış (D) ve Native
ezme (E) "hangi kod ne zaman etkin" sorusuna buradan cevap alır.

- [ ] C1 Tasarım meclisi (mimar + risk): **olay dinleyicisinin etkin olma koşulu** genel yapı olarak. Adaylar: (a) olay
      bloğunda `when <koşul>`; (b) dosya/modül düzeyinde `enabled` değişkeni ve `module.enable()`; (c) dinleyiciyi bir nesne
      örneğine bağlamak (`on mission.agent_hit … for sneaking`). P0: "gizlilik" kelimesi hiçbir yerde yok; turnusol.
- [ ] C2 `class`: alanlar (sayı/metin/nesne/liste), yöntemler (`fn`), örnek listesi (`list[N] of Camp`); bellek = slot bloğu
      ya da global dizi (D1/D5 kuralları), `slots.lock` uyumu.
- [ ] C3 Var olan şeyi sınıfa oturtmak (VISION "var olan şeyleri de isterse bir sınıfa"): `class Lord of troop where …`
      gibi tür genişletme; tasarım C1'le birlikte.
- [ ] C4 Ad alanı: `import sistemler.stamina` sonrası `stamina.drain(…)`; `pub` (dışa açık) gerekip gerekmediği; ad
      çakışması hatası.
- [ ] C5 Derleyici: modül başına üretilen tetik/betik adları kararlı (kayıt uyumu: `triggers.lock` gerekiyor mu [İDDİA] testi).
- [ ] C6 Belge: CORE-v0 "Modules", kılavuzda "kütüphane yaz, iki yerde kullan".
- [ ] C7 Sınavlar (oyunda): **aynı görme kütüphanesi iki yerde** (kaleye "gizlice gir" sahnesinde düşmana karşı; kampta
      saklambaçta yoldaşlar ebe) — sahibinin kendi örneği; stamina + sprint import zinciriyle (Alex yeniden düzenlenir);
      `class Camp` ile birden çok kamp (her biri yer + gece sayısı).
- [ ] C8 Derlem kanıtı: bir moddan bir alt sistem (ör. Diplomacy'nin bir menü + slot kümesi) sınıf/modül olarak yazılır.

**Bağımlılık:** B. **Bitti ölçüsü:** 3 sınav oyunda; aynı kütüphanenin iki bağlamda kullanımı derleyiciye kelime
eklemeden. **Bilerek yapılmayan:** paket dağıtımı (başka modun kütüphanesini indirmek): L/N.

## D — Zamanda akan kod: `wait`, kendi olayın, sıralı sahneler

**Amaç:** Sinematik, VN konuşması, görev adımı gibi zaman içinde süren işler düz kod gibi yazılır (`wait 2 seconds`,
`wait until …`); modcu kendi olayını tanımlar ve yayar (`event`/`emit`).
**Neden şimdi:** Pilot modun özü (babayla veda, sinematik, VN) bu; bugün `after` zinciriyle elle durum makinesi yazılıyor
(assembly eziyeti). C'nin etkinlik modeli olmadan "kim bekliyor" sorusu cevapsız kalırdı.

- [ ] D1 Tasarım meclisi: `wait` anlamı (Python üreteci/`await` gibi): nerede yazılabilir (görev/harita/menü bağlamı),
      iptal, aynı akıştan iki kopya, kayıt sırasında bekleyen akış (VISION: sinematik kayıtta yok, baştan oynar; varsayılan).
- [ ] D2 Derleyici: `wait` içeren gövdeyi durum makinesine böl (adım değişkeni + tek gizli dağıtıcı, D2 zamanlayıcısının
      üstüne); yerel değişkenler adımlar arası global'e taşınır (gizli, `variables.lock`).
- [ ] D3 `wait until <koşul>` ve `wait <olay>`; zaman aşımı.
- [ ] D4 `event quest_done(q: number)` + `emit quest_done(3)` + `on quest_done(q)`: kullanıcı olayları, birden çok dinleyici,
      sıra kuralı belgeli (dosya sırası sorunu: CHECKUP dersi).
- [ ] D5 Görev olayları ve harita olayları ile birlikte çalışma; menü/diyalog içinden akış başlatma.
- [ ] D6 Kayıt uyumu: bekleyen akış kayıtta ne olur (deney), kilit dosyaları.
- [ ] D7 Testler: durum makinesi altın testleri; aynı akışın kit derlemesi; zaman aşımı.
- [ ] D8 Sınavlar (oyunda): sinematik `wait` ile yeniden yazılır (satır sayısı yarıya inmeli); VN 3 sahneli konuşma (dallanma +
      bekleme); görev zinciri: "köye git → konuş → 2 gün bekle → olay" kendi olaylarıyla; ateşli/kameralı sahne (L&D his).
- [ ] D9 Derlem kanıtı: bir modun sıralı sahnesi (ör. bir sinematik/öğretici akış) UW'de.

**Bağımlılık:** C. **Bitti ölçüsü:** 4 sınav oyunda; sinematik kodu eskisinin yarısı; testler yeşil.
**Bilerek yapılmayan:** gerçek çok iş parçacığı (motor tek iş parçacıklı; yalnız sıralı akış).

## E — Native'i adla ezmek, sarmak, kapatmak (D8)

**Amaç:** Native'in herhangi bir kaydını (menü, seçenek, diyalog, betik, tetik, eşya, asker, parti…) kararlı adıyla
değiştirmek, önüne/arkasına kod eklemek, kapatmak; Native değişirse derleme durur.
**Neden şimdi:** "Native üstüne mod" yarısının çekirdeği; başlangıç akışının (A1) ve krallık sınavının tam çözümü buna
dayanır. B–D'nin değer ve akış modeli ezilen kodun içinde de kullanılır.

- [ ] E1 Tasarım meclisi: `override <tablo>.<ad> { … }` (tamamen yerine), `wrap script.<ad> { before {…} after {…} }`,
      `extend` (var: menü), `disable <tablo>.<ad>` (giriş kesme; mezar taşı yok, eski karar), koşullu ezme (`when`).
- [ ] E2 Kararlı ad ve parmak izi: ezilen Native kaydının içeriği değişirse derleme durur (VISION); `uw explain` etkisi
      (neyi kapatırsan ne ulaşılamaz kalır) derleme raporunda.
- [ ] E3 Tablolar tek tek (hepsi aynı genel kural, tabloya özel Rust kodu en az): menü + seçenek, diyalog satırı (bugünkü
      `talk` genelleşir), betik, basit tetik, görev şablonu tetiği, eşya alanları (`override item.x { thrust_damage = … }`),
      asker, parti, fraksiyon, sahne nesnesi.
- [ ] E4 Krallık araştırması: Native'in `game_start`'ında krallık/merkez kurulumu, `kingdoms_begin..end`,
      `centers_begin..end` aralıkları, gerekli slotlar; yeni kaydı aralığa sokmanın genel yolu (aralık sabitlerini kitten okuyup
      kaydırmak mı, Native'i sarmak mı). Kanıt `docs/bilgi/`.
- [ ] E5 Testler: her tablo için ezme/sarma/kapatma altın testi + Native değişti hatası testi.
- [ ] E6 Kayıt uyumu: ezilen kaydın id'si değişmez (hardwired sıra, VISION değişmezi); deney.
- [ ] E7 Sınavlar (oyunda): **yeni krallık + lord + şehir** Native'e dokunmadan (eski listedeki son madde); Native prologunu
      ve karakter yaratmayı `disable`/`override` ile kaldırıp kendi soruların ("5 dakika" ölçüsü, VISION Faz 1); bir eşyanın
      hasarını ezmek; bir Native betiğini sarmak (ör. savaş sonu ganimetine ek); bir menü seçeneğini kaldırmak.
- [ ] E8 Derlem kanıtı: Diplomacy türü bir modun Native'i ezdiği 3 yer UW'de.

**Bağımlılık:** D (akış), A1 (başlangıç bulgusu). **Bitti ölçüsü:** 5 sınav oyunda; VISION Faz 1 bitiş çizgisinin
`override`/`disable` maddesi işaretlenir. **Bilerek yapılmayan:** Native'i toptan dosyalara çevirmek (G).

## F — Native'i okumak: `uw view` %95

**Amaç:** Native'in her satırı çekirdek dilde okunur ve geri derlenince aynı işlemi üretir.
**Neden şimdi:** E'de ezmek için önce görmek gerekir; görünüm kalitesi aynı zamanda dilin eksik listesidir (görünümde kit
biçiminde kalan her satır = dilde yazılamayan şey).

- [ ] F1 Ölçüyü bloğa geçir (blok yazımı sayılsın).
- [ ] F2 Atama/aritmetik (`assign`, `store_*`, `val_*`): yerel `let`, Native global `global.x` (≈%35).
- [ ] F3 Döngüler (`try_for_range/agents/parties/prop_instances`) → `for` (≈%12).
- [ ] F4 `call_script` → `script.<ad>(…)` (≈%18).
- [ ] F5 Slotlar → `x.<slot_adı>` alan yazımı (≈%15).
- [ ] F6 Metin ve konum blokları (`str_store_*`, `position_*`) katlanır: `"{…}"`, `p.x`.
- [ ] F7 Kayıt bütünü: bir menünün/diyaloğun tamamı (metin, seçenekler, atlamalar) tek dosya görünümü; `uw view menu.X`.
- [ ] F8 Gidiş-dönüş testi: her görünen blok geri derlenip işlem dizisiyle karşılaştırılır (bugünkü kural, tüm tablolar).
- [ ] F9 Sınav: sahibi Native'in bir menüsünü (ör. `village`) UW olarak okuyup bir seçeneğin ne yaptığını Module System'e
      bakmadan anlatabiliyor; A3 gibi bir sorunun kökünü görünümle buluyor.
- [ ] F10 Derlem: M4, 17 modun derlenmiş `.txt`'leri üzerinde görünüm yüzdesi (dilin genel kapsaması ölçüsü).

**Bağımlılık:** B (değerler), E paralel olabilir. **Bitti ölçüsü:** `uw view` ≥ %95, gidiş-dönüş yeşil; F9 sahibi denedi.

## G — Native bir UW projesi olarak (Yön 2'nin iskeleti)

**Amaç:** `uw new --native` Native'in tamamını klasörlere ayrılmış, okunur, **düzenlenebilir** UW dosyaları olarak verir;
derlenince oyun Native ile aynı oynar.
**Neden şimdi:** F okumayı verdi; G "istemediğini sil, istediğini o dosyada değiştir" isteğini verir (VISION Yön 2,
"Native, dille yazılmış, alınabilen, değiştirilebilen ve kısmen bırakılabilen bir kod").

- [ ] G1 Klasör düzeni tasarımı (konu başına: `native/menus/town.uw`, `native/scripts/economy/…`); adlandırma, okunur adlar
      (`town_6` = Praven, editör ipucu).
- [ ] G2 Dökücü: bütün tablolar → `.uw` (görünüm F'nin yazıcısı); kayıtlar `new … { … }` biçiminde.
- [ ] G3 Geri derleme eşitliği: dökülmüş projeden derlenen `.txt` ile Native'in `.txt`'i karşılaştırılır (bayt ya da anlam
      eşitliği; fark raporu).
- [ ] G4 Karışık kip: Native dosyalarının bir kısmı UW'ye dökülmüş, kalanı "Native + fark" kipinde (E) — ikisi bir arada.
- [ ] G5 Silme ve bağ denetimi: bir dosya silinince ona bağlı olanlar derleme hatası ("şunu kullanan 4 yer var").
- [ ] G6 Kayıt uyumu: Native kaydı dökülmüş projede açılıyor mu (hardwired sıra).
- [ ] G7 Sınavlar (oyunda): dökülmüş Native ile yeni oyun, bir savaş, kaydet/yükle Native gibi; dökülmüş projede Native'in bir
      sistemini (ör. turnuva) silip oyunun açılması; bir şehrin menüsünü dosyasında değiştirmek.

**Bağımlılık:** F, E. **Bitti ölçüsü:** 3 sınav oyunda; G3 eşitliği yeşil.

## H — Motorun %100'ü: kalan işlemler, bütün kancalar, kaçış kapısı

**Amaç:** Kitin 1060 işleminin her biri, 45 `ti_*` + 49 `game_*` kancasının her biri UW'den erişilir; yetmeyen yerde ham
Module System satırı yazılabilir.
**Neden şimdi:** "Sıfır tavan" (Perspektif Anayasası 3). E–G'de çıkan eksikler burada kapanır.

- [ ] H1 Kalan 47 işlem (`uw coverage` "skipped" listesi): her biri ya genel kurala bağlanır ya da nedeni belgelenir
      (ör. yalnız çok oyunculu).
- [ ] H2 `game_*` kancaları dönüş değeriyle: `on game.party_speed_multiplier(p) { return 120 }` (`set_trigger_result`/`reg0`
      kuralı kitten); hepsi için test.
- [ ] H3 `ti_*` kancalarının hepsi bütün kayıt türlerinde (eşya, sahne nesnesi, görev, harita) parametreleriyle.
- [ ] H4 Kaçış kapısı: `ms { (agent_set_speed_modifier, ":a", 120) }` satır içi Module System (Pascal'daki satır içi asm);
      yerel/global adlar UW değişkenine bağlanır; uyarı ("bunun UW karşılığı var").
- [ ] H5 Presentation tam: bütün overlay işlemleri, tableau, kaydırma kutusu; ekran std'si için zemin.
- [ ] H6 Görev şablonu tanımı UW'de: giriş noktaları, takımlar, görev tetikleri (`mission_template x { entry 0 … }`).
- [ ] H7 Sınavlar (oyunda): dalga dalga gelen düşmanlı arena (kendi görev şablonun); parti hızı kuralı (`game_*` kancası);
      kendi tableau'lu bir ekran (sancak/portre); bir işlemi yalnız `ms {}` ile kullanmak (kaçış kapısı çalışıyor).

**Bağımlılık:** E–G'nin eksik listesi. **Bitti ölçüsü:** `uw coverage` 1060/1060 (ya da belgeli istisna), 4 sınav oyunda.

## I — Sıfırdan dünya: `base: empty` ve her şeyi modcu tanımlar

**Amaç:** Modcu boş tabanla başlar; şehrini, krallığını, kültürünü, lordunu, eşyasını, sahnesini kendisi tanımlar
(VISION "sonsuz ihtimal").
**Neden şimdi:** 28 tablo UW'den tanımlanabilir hâle geldi (E, H); boş tabanın motor ön koşulları (TEFTİŞ B.3 [İDDİA])
artık denenebilir.

- [ ] I1 Boş taban ön koşulları deneyi: `trp_player`, `p_main_party`, zorunlu `game_*` dönüşleri; her biri [DENEY].
- [ ] I2 28 tablonun her biri sıfırdan `new` ile (şema `kit-meta/records/`), denetleyici (`uw_check`) her alanı tanır.
- [ ] I3 Dünya ilişkileri: şehir → krallık, lord → krallık/şehir, kültür → asker ağacı; bağ denetimi (sahipsiz şehir hatası).
- [ ] I4 Karakter tanımı: yüz, stat, beceri, envanter, dolaştığı yer (VISION 2026-11-16 notu).
- [ ] I5 Ön ayar listesi: `native`, `empty`, (ileride) `native haritası içi boş`.
- [ ] I6 Sınavlar (oyunda): boş dünyada tek şehir + tek krallık + tek lord, oyuncu şehirde başlar; lord haritada dolaşır,
      konuşulur; kendi kültürünün asker ağacı yükseltilir.

**Bağımlılık:** H. **Bitti ölçüsü:** 3 sınav oyunda, boş tabanla.

## J — Varlıklar ve harita: dosyayı koy, UW halletsin

**Amaç:** Model, doku, ses, müzik, harita; modcu dosyayı klasöre koyar, kodda adıyla kullanır.
**Neden şimdi:** I ile kendi dünyası olan modcunun bir sonraki duvarı varlıklar (sahibinin deneyimi yok, VISION).

- [ ] J1 Varlık klasörü düzeni ve adlandırma; `module.ini`/`.brf` kaydı derleyicinin işi.
- [ ] J2 Doku/model: `.dds`/`.brf` yerleştirme, eşyada `mesh "kendi_kilicim"`.
- [ ] J3 Ses ve müzik: `sounds`, `music` tabloları dosyadan.
- [ ] J4 Harita: yükseklik haritası + arazi boyama → harita dosyası (deniz, göl, nehir, dağ, orman); ön ayar.
- [ ] J5 Sahne: sahne nesnelerini koddan yerleştirme ve kaydetme (editörsüz), mümkün olan kadar.
- [ ] J6 Sınavlar (oyunda): kendi kılıcın kendi modeliyle; kendi müziğin bir menüde; kendi çizdiğin küçük harita.

**Bağımlılık:** I. **Bitti ölçüsü:** 3 sınav oyunda. **Bilerek yapılmayan:** 3B modelleme aracı (modcu Blender kullanır).

## K — std: UW ile yazılmış standart kütüphane (D9)

**Amaç:** Herkesin yeniden yazdığı genel parçalar UW ile yazılıp `std` olarak gelir; derleyicide değil.
**Neden şimdi:** B–H dilin bütün yapılarını verdi; std onları kullanan ilk büyük kütüphane ve dilin kendisinin sınavı.

- [ ] K1 Liste: sırala, ara, karıştır, süz (`std.list`).
- [ ] K2 Metin: sayı biçimi, sağa/sola yasla, böl (`std.text`).
- [ ] K3 Zaman: `cooldown` (D4s'te dilden çıkan), zamanlayıcı nesnesi.
- [ ] K4 Ekran bileşenleri: liste, tablo, ayar ekranı, kaydırıcı, onay kutusu; `ui.bar`/`ui.text` std'ye taşınır.
- [ ] K5 Std kuralları: kullanılmayan atılır, kitin kuramadığı yalnız çağrılırsa hata (bugünkü kural), sürüm.
- [ ] K6 Sınavlar (oyunda): bir ayar ekranı (mod seçenekleri, kayıtta kalır); sıralanmış envanter tablosu std ile.

**Bağımlılık:** H. **Bitti ölçüsü:** std ile 2 sınav oyunda; eski sınavlardan 3'ü std'ye geçirildi ve kısaldı.

## L — Araçlar: editör, hata ayıklama, LLM dostluğu

**Amaç:** Modcu yazarken tamamlama, hata, ipucu görür; oyunda hatayı bulur; bir LLM UW'yi tek dosyadan öğrenir.
**Neden şimdi:** Dil sabitlendi (B–K); araç dilin üstüne bir kez kurulur.

- [ ] L1 LSP (`tower-lsp`): hata, tamamlama (kit adları + okunur ad: `town_6` → Praven), tanıma git, üzerine gelince açıklama
      (`kit-meta/aciklama`).
- [ ] L2 VS Code eklentisi: renklendirme + LSP; kurulumu tek adım.
- [ ] L3 Oyun içi hata ayıklama menüsü (F12, çakışma kontrolü): değişkenleri gör, olay say.
- [ ] L4 `uw report`: LLM'e yapıştırılabilir paket (hata + ilgili kaynak + log).
- [ ] L5 LLM tanıtım dosyası; ölçü: Antigravity, ChatGPT, Claude aynı 3 görevde derlenen kod üretiyor mu.
- [ ] L6 Akış şeması: modun ve Native'in menü/diyalog/betik grafiği (eldeki `uw graph` yeni dile bağlanır).
- [ ] L7 Sınav: sahibi yeni bir sınavı (kendi seçtiği) yalnız editör yardımıyla, belgeye bakmadan yazıyor.

**Bağımlılık:** K. **Bitti ölçüsü:** L7 + L5 ölçüsü.

## M — Sağlamlık: kayıt uyumu, ölçek, hız

**Amaç:** Büyük bir mod UW'de yazıldığında da derleme hızlı, oyun akıcı, eski kayıtlar açılır.

- [ ] M1 Kayıt uyumu kuralları tam: hangi değişiklik eski kaydı bozar, derleyici uyarır (`.lock` dosyalarının tümü).
- [ ] M2 Tick maliyet raporu (D2) bütün zamanlı kod için; pahalı döngü uyarısı.
- [ ] M3 Ölçek: derlemden 3 gerçek sistem (M3 çevirisi) aynı projede; derleme süresi ölçülür.
- [ ] M4 Belirlenimcilik ve bulanık test (`cargo fuzz` ya da özellik testi) ayrıştırıcı ve indiricide.
- [ ] M5 Sınavlar (oyunda): v(A) sürümünde kaydedilen oyun bu sürümde açılıyor; büyük savaşta (200 ajan) bütün sınavlar açıkken
      kare hızı.

**Bağımlılık:** L. **Bitti ölçüsü:** M5 oyunda; derleme süresi kayıtlı.

## N — Pilot mod ve öğretim

**Amaç:** Sahibinin kendi hikâyesinin bir dilimi UW ile yazılır; öğretim gösterimli.

- [ ] N1 Pilot dilim: köy, oduncu genç, avcı baba, kraliyet muhafızları, **babayla veda** (diyalog + kamera + bekleme) tek dosyada;
      sahibi kendisi yazar, Claude yalnız yardım eder (VISION his ölçüsü).
- [ ] N2 Öğreticiler: her kavram için çalışan örnek + ekran görüntüsü; sahibi video/gösterimle öğrenir.
- [ ] N3 Örnek modlar: "aç, çalıştır, kodu oku" (Alex + sınavlar galerisi).
- [ ] N4 Paket paylaşımı (`extern`/paket): bir moddaki kütüphaneyi diğerine tek satırla (sahibinin isteği; biçim küçük meclis).
- [ ] N5 Sınav: N1 oyunda; sahibi bir arkadaşa/LLM'e öğreticiyi verip birinin 1 saatte sınav yazması.

**Bağımlılık:** M. **Bitti ölçüsü:** N1 + N5.

## O — v1 kapısı

- [ ] O1 Dilin donması: CORE-v1 belgesi (gramer + anlam), sürüm numarası, değişiklik kuralı (geri uyum).
- [ ] O2 Son büyük tarama: bütün sınavlar tek deney turunda (gerileme), bütün ölçüler tabloya.
- [ ] O3 Yayın: sürüm ikilisi, README, kurulum (`uw new` her şeyi bağlar), lisans ve kişisel bilgi taraması.
- [ ] O4 `finalForm` sözleşmesi sahibinin onayıyla yenilenir; VISION bitiş çizgisi işaretlenir.

---

## Kalıcı hat: MADEN (17 açık kaynak mod)

Her durağın tarama adımı 6 bu hattan beslenir; ayrıca: M1 [x] derlem envanteri · M2 sistem okuması (durak başına ihtiyaç
olan sistemler, DeepSeek yok: Claude, küçük dilimler) · M3 UW'ye çeviri (durak sınavlarının derlem eşi) · M4 derlenmiş dosya
sınavı (F10) · M5 motor gerçekleri veritabanı (`kit-meta/engine-facts.toml`, [DENEY] sonuçlarıyla) · M6 her tasarım
sorusunda önce derlemde ara. Mod kodu kopyalanmaz, yalnız davranış incelenir.

## Bekleyen havuz (durak sonu taramasında yerleştirilir)

- "1 satır → MS" görselleri (README; `uw explain-build`?) → L adayı.
- UW Studio / TurboUW (kendi editör, canlı menü önizlemesi) → v1 sonrası; L2 VS Code ile yetinilir.
- Hikâye grafiği (ulaşılamayan aşamayı bulur) → L6 ile.
- Esnek adlar ölçüsü (sahibinin 2026-11-28 notu: atlas adlarının kaçı türler arasında çakışıyor; öneksiz ad) → B3 ya da F1.
- Modun çok dilli olması (çeviri dosyaları) → J ya da N.

## Yapılmayacaklar

- Var olan bir modu toptan UW'ye çevirip dağıtmak (modlar yalnız incelenir, sınav olarak kullanılır).
- Native'in eski sürümlerinin kayıt dosyalarıyla uyum (UW projesinin kendi kayıt uyumu `.lock` dosyalarıyla korunur).
- Multiplayer (sahibinin kararı; fork'a açık).
- WSE2 çekirdekte (ileride isteğe bağlı hedef profili).
- Kitin `process_*.py` dosyalarını yeniden yazmak.
- Native girdisi silme / mezar taşı (giriş kesme kullanılır, E1).
- Mekaniğe özgü kelime (`sprint`, `stealth`, `cooldown` …) derleyicide; mekanikler modcunun ya da std'nin UW kodudur.
