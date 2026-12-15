# Oyunda denenecekler

## Yarın yapılacaklar (sırayla — her madde kısa, altına gördüğünü yazman yeterli)

Kurulum hazır: **merchant**, **fn_value**, **bos_taban_deneme** ve **alex** modları
Warband'a kurulu. Sen hiçbir şey kurmuyorsun; launcher'dan modu seçip Yeni Oyun açıyorsun.

Genel kurallar:
- Her maddeye **Yeni Oyun** ile başla, eski kaydını kullanma.
- Karakter yaratma ekranı yine çıkacak; bilinen durum, geç oyuna gir.
- Takıldığın yerde Sonuç satırına ekrandaki yazıyı aynen yaz, sonraki maddeye geç.
- "denemedim" yazman da bilgi.

---

### 1) Merchant — kervan tekrarı ⭐ (en önemli, ~5 dk)

- **Yap:** merchant modunda Yeni Oyun → kasabada **"Lonca kervanını yola çıkar"** (100 dinar).
- **Görmen gereken:** Haritada küçük bir **at arabası/mule simgeli** parti çıkıyor (şehir simgesi değil). Kervan hedefe yürüyor, varınca deftere varış yazılıyor, sonra geri dönüyor.
- **Geçen sefer:** kervan şehir simgesiydi ve saniyeler içinde geri dönüyordu, defter de yanlış "vardı" yazıyordu. İkisi de düzeltildi, tekrarı bu.
- **Sonuç:** ____  kervan çıkıyor ama bikaç sorun var birincisi kervanla konusunca haritada tıklayıp yanına gidince saldırabiliyoruz???!?!, benim ismim de yazıyo kervanda sanki ben de varım gibi olmamama ragmen, mikro hatalar ise kervanla alakalı hiçbişe yapmadım amk kervan yolla dedim ama ne yolladım ne kadar oylladım ne hesabı yaptım hiçbişe yapmadım bunla mikro ama aşırı onemli değil, ve alt tab yaptım geri dondum oyun kapandı amk
  - **Tekrar (AI, 2026-12-13):** merchant güncel derleyiciyle yeniden kuruldu. Kervanı yolla; kadro listesinde artık kendi adın olmamalı; kervana tıklayınca konuşma açılmalı. Ne gördüğünu tekrar yaz.<br><br>sonuç: tamam aren gozukmuyo da saçma şeyler oluyo diyalogda tum diyalogları ss aldım bak hepsine önemli olanlar ss aldım bak
  - **Tekrar-2 (AI, 2026-12-13):** Görüntülerden kök neden bulundu: (1) "Aren toprakları" — yolculuk metni iki parti slotundan besleniyor, ikisi de boştu (0 = senin partin); artık yazılıyor. (2) Soygun/haraç seçenekleri Native kervan diyaloğunun parçası; önerinle kervan artık senin krallığının faction'ıyla gidiyor, kendi kervanını soyamazsın. Merchant yeniden kuruldu — kervanla konuşup yolculuğunu sormanı rica ederim.

### 2) Merchant — hızlı tur (~10 dk)

Tek Yeni Oyun'da hepsi:

1. **Açılış:** Praven sokağında başlıyor musun, paran 140 dinar mı? &#32;
   Geçen sefer: "evet, karakter ekranında çıktı mesaj" dedin.<br>şimdi: evet ama hala o  karakter stat ekranı ve yüz editour filançıkıyo hala
2. **Lonca defteri:** Şehir menüsünden **"Lonca defteri ve mühürlü seferler"** → altta kalıcı **"Durum:"** satırı var mı?
   Geçen sefer: "evet var" dedin.
3. **Yağ seferi:** **"Praven → Suno: yağ testisi (40 dinar)"** → Suno'ya kendin yürü, teslim et. Ücret deftere işleniyor mu?
   Geçen sefer: "deftere yazıyor; Q görev menüsünde görev kaydı yok" dedin (tasarım gereği sefer deftere yazılıyor, görev değil — sorun değil).
4. **Kaydet-yükle:** Kervan yoldayken kaydet, çık, yükle. Defter/dinar aynı mı?
   Geçen sefer: "evet öyle" dedin.
5. **Lordla konuş:** Herhangi bir lord. Diyalog açılıyor mu?
   Geçen sefer: "standart oyun diyaloğu, sorunsuz" dedin.
6. **Sahnede yürü:** Karakter normal hareket ediyor mu?
   Geçen sefer: "normal yürüyor/zıplıyor" dedin.

- **Sonuç:** ____ evet ddzgunce yuruyebliyo filan karakter

### 3) fn_value — tur 2 (~5 dk) ⭐

- **Yap:** fn_value modunda Yeni Oyun → bir sahneye gir (Praven sokağı olur) → **Q**.
- **Görmen gereken:** 7 satır mesaj. **"target ran, 21 doubled is 42"** satırı **3 kez** çıkıyor mu?
  (Sıra: doğrudan çağrı → ham dolaylı çağrı → UW'nin kendi dolaylı çağrısı.)
- **Geçen sefer:** hedefe ulaşıldı ama parametre "0" okundu; o turda ham sayı ölçeklenmeden yazılmıştı, tur 2 bunu kesinleştiriyor.
- **Sonuç:** ____ evet, ss koydum klasöre&#32;

### 4) Boş taban — açılış tekrarı (~10 dk) ⭐

- **Yap:** bos_taban_deneme modunda Yeni Oyun aç.
- **Görmen gereken:** Oyun takılmadan haritaya geçiyor; **"bos taban: merhaba"** mesajı görünüyor; paran **300 dinar** artmış.
- **Geçen sefer:** açılışta `strings.txt` hatası verdi, ana menüye bile giremedin. O hata düzeltildi; yine de başka bir açılış hatası çıkarsa ekrandaki yazıyı aynen yaz (devamını tek tek kapatıyoruz).
- **Sonra:** Bir lordla konuşmayı dene — diyalog açılıyor mu?
- **Sonuç:** ____ oyuna girdim background yok filan dedi yeni oyuna başlayı tıkladım kaldı oyle alt f4 yaptım çıktım takılmıştı çunku ss attım klasörde var oyuntesti_ss klasöründe
  - **Tekrar (AI, 2026-12-13):** Ekran görüntüsü teşhisi verdi: `get_object failed for mesh: main_menu_background` — boş taban artık mesh'lerin gerçek kaynak adlarını tohumluyor; `bos_taban_deneme` yeniden kuruldu. Ana menüde arka plan görünmeli; Yeni Oyun'da yine takılırsan ekrandaki yazıyı aynen yaz (devamı tek tek kapatılıyor).<br><br>sonuç: bu sefer de skills.txt filan yok dedi abibunu yama yama deneye deneye yapamayız kapsamlı bişey yapmak lazım buna sonraya bırakabilirz bu tmaamen boş olan bi şeyse yani öncelik bu değil daha kapsamlı bakmak lazım cunku yama yama yapmak olmuyo
  - **Tekrar-2 (AI, 2026-12-13):** Haklısın — yama yama yerine sistematik denetim yaptım: boş taban çıktısını Native mod dosyalarıyla dosya dosya karşılaştırdım. Tek gerçek eksik skills çıktı (37/42 kayıt — son 5 eksikti), o tamamlandı (42), mod yeniden kuruldu. Başka eksik dosya bulamadım (game_variables kurulumda geliyor). Yine de takılırsan ekrandaki yazıyı aynen yaz; artık liste daraldı.

### 5) alex — arayüz kontrolü (~5 dk)

- **Yap:** alex modunda bir sahneye gir (köy/şehir meydanı olur).
- **Görmen gereken:** Sol altta **"Stamina: …"** çubuğu ile sol üstte **"Friends: … Foes: …"** yazısı **aynı anda** ve titremeden duruyor mu?
- **Geçen sefer:** versiyon karışıklığı yüzünden deneyemedin (haklıydın, o işi ben hallettim — kurulu ve güncel).
- **Sonuç:** ____  evet titremeden duruylar guzel

### 6) UW Studio — BRF görsel kontrol (~5 dk)

- **Yap:** UW Studio'da bir at `.brf` mesh'i ve bir zırh (bodyarmor) mesh'i aç.
- **Görmen gereken:** Modelin üstünde **doğru doku** var mı? (Geçen sefer: zırh düz beyaz çıktı, at mesh'inde başka doku göründü.)
- **Arka plan tanısı (2026-12-13):** Arka uç zincirini gerçek Native dosyalarıyla tek tek doğruladım: mesh→materyal (kardeş dosya `materials.brf`)→doku dosyası→DDS→PNG dönüşümü hepsi çalışıyor (`horse_a` ve `mail_and_plate` doğru çözülüyor). Kalan şüpheli ön yüzün doku/UV gösterimi ya da geçen seferki eski sürüm. Sen güncel sürümde görsel onayı ver; hâlâ bozuksa ekran görüntüsü at, ön yüze geçiyorum.
- **Sonuç:** ____ hala hatalı oyuntestlerissler klasöründe studio ss diye kalsör var ssler iattım oraya bkaç ornek
  - **Tekrar-2 (AI, 2026-12-13):** Görüntüleri inceledim: (1) Beyaz zırh (`2full_plate_armor.lod3`) görüntüleyici hatası değil — `full_plate` malzemesi modun hiçbir dosyasında yok (sadece `ZT_full_plate` var); oyunda da öyle görünür. (2) Bacaklardaki doku çözülüyor (HgV, kardeş dosyadan) — o mesh'in dokusu o; oyundaki hâliyle karşılaştırırsan farkı yaz. Dosyalar artık açılıyor (rfver düzeltmesi) ve panel klasörü listeliyor.<br><br>"Özet okunamadı:

C:\Users\yasink\Desktop\gerekli+d

ev\universal_warband\warband-

opensource-mods\Light&Darkness

- Heroes of Calradia1.040

TR\Resource\wb_plus_blackjack_ite

m.brf: invalid BRF at offset 722:

mesh '21button' vertex pos_idx

16777215 out of range (4 positions)" boyel hata veryo bazılarında<br><br>bazıralrı dogru bazıalrı hatalı filan değişik garip bişey olmuş amk<br><br>ve niye abi kendisi listelemiyo brf dsyalarını brf editorde mod kalsrounu açmışım hala bana "dosya seç" diyo amk btunleşik yapsana mod klasörünü açınca o bulsun listeleisn niye ayrı program gibi seçtiriyo ugrastrııroy bidaaha&#32;
  - **Tekrar (AI, 2026-12-13):** İki düzeltme de yapıldı, UW Studio exe'si yeniden derlendi: (1) rfver'sız mod BRF'leri artık açılıyor (`wb_plus_blackjack_item.brf` dahil — kök neden bulundu: dosya sürümü yoksa 1.011 düzeni); (2) BRF paneli, Studio'da açtığın mod klasöründeki .brf'leri otomatik listeliyor (sol sütun üstü). Yeni exe ile tekrar bak; hâlâ açılmayan dosya olursa adını yaz.

---

## Takılırsan

Hiçbir sorun değil. Hangi ekranda olduğunu ve ne yazdığını Sonuç satırına aynen yaz,
sonraki maddeye geç. Yarım kalan deneme de bilgi.

---
## Diğer açık denemeler (yarınki listenin altında — sırası gelince tek tek bakılır)

Aşağıdaki maddeler eski sayfadan aynen korundu; üstteki yarın listesi bitmeden bunlara
başlama. Denenmiş ve sonucu yazılmış eski deneyler `docs/arsiv/checkup-2026-12.md`'de.

## E11 — `override` menü denemesi (2026-12-06, oyunda henüz denenmedi)

Küçük bir deneme modu. Kurmak için proje klasöründe bir kez şunu çalıştır: `cargo run -q -p uw_cli --bin uw -- build examples/probes/override_menu_probe`, sonra Warband launcher'ında bu modu seçip **yeni oyun** aç. Dünya haritasında **Kamp** düğmesine bas.
1. Başlık **"UW override: a quiet camp. What now?"** olmalı ve kamp resmi hâlâ görünmeli.
2. Ekranda **"UW override: the camp menu opened (after Native)"** yazısı çıkmalı.
3. **"Wait here for some time."** seçeneği olmamalı.
4. **"Resume travelling."** yerine **"UW override: break camp and ride on."** yazmalı; ona basınca yolculuk sürmeli ve **"UW override: Native's resume ran (after Native)"** yazısı çıkmalı.

- **Sonuç: the camp menu opened afet narive gibibieşy yazdı kampa basınca, ama yolculuga devam et yerine dediğin şey yazmadı**

## Override metin cevabı ve uw log notu denemesi (2026-12-06, oyunda henüz denenmedi)

1. **Override metin cevabı denemesi:** `override_probe` kurulu. Launcher'da `override_probe`'u seç, yeni oyun aç, **I** tuşuyla envanteri aç. Altınını **"N UW denars"** diye görmelisin. Tüccarda 100'den ucuz bir eşyanın fiyatı hâlâ **"N denars"** yazmalı.

- **Sonuç: hayır normal kendi paramızı yazıyo hala dukkanda da aynı fiyatlar n uw filan yazmıyo**

2. **`uw log` tuzak notu denemesi:** Bir oyun oturumundan sonra `uw log` çalıştır. SCRIPT ERROR satırlarının altında **"kit trap"** notu çıkıyor mu, işlem adı doğru mu bak (opcode çözümü gerçek günlükte henüz doğrulanmadı).

- **Sonuç:** &#32;

## D — `wait` denemesi (2026-12-07)

Oyunda çalıştı (sahibi): sahnede 2 saniye arayla sayma; K ile durdurma; haritada `wait 1 day`, kaydet-yükle sonrası da. Durdurma yazısı bir sonraki sayının zamanında çıktı: deneme kodu bayrağa beklemeden sonra bakıyordu, `cancel()` ile anında oldu (mod kodu, dil hatası değil).

**`wait 1 day` 6 saat erken bitti → düzeltildi, oyunda doğrulanacak.** Ölçüm (sahibi, yeni oyun): "starts at hour 0, time of day 6" → "24 hours passed, time of day 0". Derleyici artık sayaç ile günün saatinin büyüğünü alıyor (KNOWLEDGE "Saat sayacı").
1. `wait_probe`'u yeniden kur, yeni oyun aç, bir sahnede **K**, sonra kampta bekle. İki satırda da **time of day 6** yazmalı. ("hours passed" 30 yazabilir: o satır motorun ham sayacını gösterir.)

- **Sonuç: ilk başta hours 0 of day 6 filan dedi soonra kamp kuru bekledimsonrasabaha doru hourspassed 30day of 6 dedi (fazlademişolbilr)**

## Tüccar modu denemesi (2026-12-07, oyunda henüz denenmedi)

1. `cargo run -q -p uw_cli --bin uw -- build examples/merchant` ile kur, yeni oyun aç, Praven'in şehir menüsünde **"Lonca defteri ve mühürlü seferler"** seçeneğine bas. Defter açılmalı ve **"Praven → Suno: yağ testisi (40 dinar)"** seçeneği görünmeli.

- **Sonuç: çalıştı**

## Henüz düzelmeyenler (tekrar deneme gerekmez)

### Örnek: `ui_probe` ekranı açılıyor ama düzeni kötü (2026-12-07, sahibi denedi)

Ekran açıldı; yazılar ve düğmeler iç içe giriyor, açılır liste çalışıyor ama gri durduğu için çalışmıyor gibi görünüyor. Yerleşim ve renkler `examples/probes/ui_probe/main.uw` içinde elden geçecek (gri görünümün nedeni henüz bilinmiyor).


### ~~Derleyici: `game.character_level(troop)` yazılamıyor~~ (2026-12-06; düzeldi: `game.character_level(troop.player)` ve `player.character_level` yazılıyor, test `crates/uw_core/tests/foreign_getters.rs`)

- `game.character_level(troop)` yazılamıyor ("unknown property"): kitin `store_character_level` işlemi `game` öznesinde ve nesne parametresi alıyor; `game.attribute_level(troop, ca.x)` çalışıyor ama bu çalışmıyor. Genel kural düzeltilecek.

### Derleyici: CodeRabbit'in ertelenen bulguları (2026-12-07, büyük birleştirme; oyunda denenecek bir şey yok)

Düzeltilenler (2026-12-10 gece uzlaştırması, git kanıtlı): kendini `wait` öncesi başlatan akış reddi + renk sabiti (`1c6e1b3`); `--debug` serbest örnek notu (`663c7cb`); büyük harfli `override script` eşleşmesi (`2edece6`); `uw view …#x` sayı olmayan ek reddi (`47e675d`); atlas-kit denetimi (`47e675d`, kit hash yoksa yalnız raporlar). Kalanlar:
- `uw_check`: `override` ya da kopya kayıtta bir listenin eleman sayısı değiştirilemez (`same_shape`, `crates/uw_check/src/lib.rs:316-344`); hata verir, bozmaz. **Açık.**
- CodeRabbit'in ikinci turu yarım kaldı; `uw_decomp` elle incelendi (DEVIR), `merchant` sonucu hâlâ doğrulanmadı. **Açık (merchant kısmı).**

### Derleyici: CodeRabbit'in ertelenen bulguları (2026-12-06, C1.4 / C3.3 düzeltme turu; oyunda denenecek bir şey yok)

Düzeltilenler: `uw rename module` başka dosyanın üstüne yazmıyor, geçici kilit yalnız yeni dosya olarak açılıyor, eski kilitte elle yeniden adlandırma derlemeyi durduruyor, `Camp(a(), b())` metinleri birbirini ezmiyor. Ayrıca (2026-12-10 gece uzlaştırması, `f508523`): atomik taşıma (OS tek adım), süreçler arası kilit ve adlandırmada en uzun eşleşme — aşağıdaki üç rename maddesi kodda kapalı. Kalan:
- Kurucu: satır artık değerlerden önce alınıyor. Bir değer eski bir tutamaçla aynı satırın metnini okursa yeni metni görür (`Camp(label = "yeni", copy = eski.label)`); bir değer satır boşaltırsa (`max 1` doluyken) kurucu yine `none` verir. İkisi de seyrek; metinleri satır yerine geçici bir yerde tutmak çözer. **Açık (doğrulanmadı).**


### Derleyici: CodeRabbit'in bıraktığı küçük bulgular (2026-12-05; oyunda denenecek bir şey yok)

- `inline fn` gövdesindeki bir hata, fonksiyonun yazıldığı dosya yerine çağıran dosyanın adıyla gösteriliyor (satır doğru). **Açık (doğrulanmadı).**
- ~~`every count when …` toplama sanılabilir~~ — düzeldi (`c0d6989`, ayrıştırıcı kenarları turu).
- ~~İç içe `when` testi iki koşulu ayrı ayrı denetlemiyor~~ — düzeldi (`2edece6`, test kanıtlı).
- (`call.script(<sayı>)` kit çökmesi 2026-12-05'te düzeldi: sayı önce bir yerele konuyor.)

### Derleyici: kitin `global.current_town` gibi değerleri türsüz (2026-12-05, README örneği yazılırken bulundu)

- `global.current_town.mill` "unknown name" veriyor; aynı değer `fn has_mill(v: party)` parametresine verilince `v.mill` çalışıyor.
    Kitin küresel değişkenleri tür taşımıyor (hangi tabloyu tuttuğu bilinmiyor). Makro, küçük: B'nin tür işinde ele alınmalı

    (kitten tür çıkarımı ya da `global.current_town as party`). Oyunda denenecek bir şey yok.

### Derleyici: CodeRabbit'in ertelenen bulguları (2026-12-05, B2.7/B3 birleştirmesi; oyunda denenecek bir şey yok)

Düzeltilenler: `sum - 1` artık çıkarma; iç içe `let t` dış `t`'yi ezmiyor; `while` içindeki `return (a, b)`. Kalanlar (kenar durum ya da eskiden beri var):

- ~~`for i` sayacı `:i_n` çakışması~~ — düzeldi (`2edece6`, `:_uwforN`).
- Demet döndüren bir fonksiyonun her yolu demet döndürmeli denetimi yok (tek değerli fonksiyonlarda da yok); `return (troop, 2)` türleri bildirilen türle karşılaştırılmıyor. **Açık (doğrulanmadı).**
- ~~Bit işlemleri ve `+ - * /`: sol taraf çağrıdan önce okunur~~ — düzeldi (`a2a3b45`; CHANGELOG: "x + f() reads x before f runs").
- `count i in 0..3 << 1`, `sum (i+1) * 2 for …`, `50% for`, `while count max …` ayrıştırma kenarları ve `<<` taşma denetimi düzeldi (`c0d6989`). Doğru/yanlış değerin `sum`'a girmesi ve kit konum sonucu bulunamazsa tanımsız kalma: **doğrulanmadı — açık sayılır.**

### 3. tur sonucu (2026-12-05): #1–#7 ve değirmen seçeneği çalışıyor. Ertelenen mikro hatalar

Sahibinin sözü: "şimdi mikro hatalara bakma, derleyici ve dil daha önemli". Üçü de ilk bakışta sınav kodunun hatası \[mikro\];

derleyici işi bir durağa gelince bakılacak.

1. Eğitim bayrakları yola göre dizilmiyor, karakterin hemen önüne çıkıyor. \[mikro\]
2. `alex`: değirmen kuruluyor ama haftalık bütçe raporunda görünmüyor. \[mikro adayı; Native raporuna satır ekleme yolu bakılacak\]
3. Free Company: "çavuş ekibi" isimleri doğru ama teçhizatı Svadyalı milisle aynı. \[mikro\]

Hepsi yol haritasında; düzelince burada "tekrar dene" diye yeniden çıkacaklar.
### Eski turlardan açık kalanlar (2026-11-29 5. tur ve 2026-11-30 Free Company 2. tur; ayrıntı arşivde)

1. Hesap makinesinin düğmeleri ara sıra takılıyor. Neden henüz bilinmiyor; tek denemeyle bakılacak.
2. Ekran açıkken Esc oyunun duraklatma menüsünü de açıyor (motor davranışı adayı; başka modların çözümüne bakılacak).
3. Yoldaşlarla gezilebilen kamp: yeni sınav, önce tasarlanacak.
4. Kamp menüsünden yeniden dinlenince parti birkaç adım yürüyor ve dinlenme 8 saat dolmadan dönüyor. Neden bilinmiyor.
5. Ağaç yalnız belli açılardan vuruluyor, devrilince altı açık görünüyor (seçilen ağaç modeli).
6. Konuşma kutusundaki ve günlükteki kafa (portre) küçük, ayarlanamıyor [makro adayı].

## Sahibi sayfaları — gece hazırlandı (2026-12-10), oynanması sabah

### S0 — `uw_sim` oyunda karşılaştırması (2 dk)

**Ne değişti:** Oyunsuz simülatör (`uw_sim`, 75+ işlem) ile aynı hesabı oyun içinde yapıp karşılaştıracağız.

1. Beş işlemlik zincir (`assign`, `store_add`, `store_mul`, `store_div`, `display_message`): oyun içinde küçük bir deneme betiği `:x = 7`, `:x += 5`, `:x *= 3`, `:x /= 2` yapıp sonucu ekrana yazsın. Ekranda **18** görünmeli.
2. Aynı zincir `uw_sim` ile hesaplanır, sayı aynı mı bak.

**Beklenen:** Ekrandaki sayı 18. Fark çıkarsa simülatörün o işleminin anlamı yanlıştır.
- **Sonuç:**

### A6 — Deney turu (20 madde, her biri ≤5 dk)

**Ne değişti:** A6 deney turu tanımlı ama henüz oynanmadı; ham yama yükleyici isteyen maddeler (aşağıda işaretli) o araç yoksa atlanır.

1. **Native belleği** (alex): yoldaş ilişkisi + liste + köy fiyatı doğru kalıyor mu? Sonuç:
2. **`s68`/`pos64` yaz-oku** (çekirdek): olumluysa havuz üst bölgeye taşınır. Sonuç:
3. **`troop_set_slot <depo> 5000`, kayıt boyu, yükleme** (çekirdek): Sonuç:
4. **Köy büyüğü hitap + `{s64}` metni, sonra "my Lord"** (çekirdek): Sonuç:
5. **`set_player_troop` + `change_screen_map`** (çekirdek): Sonuç:
6. **Haritada aralık 0 basit tetik sayacı** (çekirdek): duraklamada/menüde sayıyor mu? Sonuç:
7. **Görevde 60 sn sonra `store_current_hours`** (çekirdek): saat ilerliyor mu? Sonuç:
8. **Aralık 0 haritada 16×5 durum, FPS düşüşü** (çekirdek): düşüş >%2 ise iş saatlik dağıtıcıya katlanır. Sonuç:
9. **`wait`'li kayıt** (ham yama): haritada 2 gün / görevde 30 sn bekleyip kaydet-yükle. Sonuç:
10. **`start_background_presentation` + `start_presentation`** (çekirdek): HUD menü ekranında kalıyor mu? Sonuç:
11. **`game_get_troop_wage` kanalları** (ham yama): yalnız `reg0` / yalnız `trigger_result` / ikisi / iki kez. Sonuç:
12. **Yeni `"@…"` metni öne ekle, eski kaydı yükle** (çekirdek): Sonuç:
13. **Eski tip `triggers` `ti_once`, kaydet, kaydır, yükle** (ham yama): Sonuç:
14. **`menu_demo` görünüm eşitliği** (eski ön yüz): Sonuç:
15. **`try_for_range 0..N` N=1e5/1e6/1e7 donma süresi** (çekirdek): Sonuç:
16. **Derle-kaydet-ekle-derle-eski kayıt** (çekirdek): alan+liste+asker ekleyip eski kaydı yükle. Sonuç:
17. **Boş gövdeli `game_*` ya da eksik betik; kit kaydı elle değişti** (ham yama): parmak izi çıkıyor mu? Sonuç:
18. **Kodsuz başlangıç** (ham yama, kit boş modül): yeni oyun, savaş, kasaba, ücret. Sonuç:
19. **Menü seçenek sınırı**: `village` menüsüne 25. seçenek (değirmen hipotezi). Sonuç:
20. **Eski alex kuyruğu**: telefon, notlar, kamp, sinematik, dost selamı, yeni asker, ağaç, hesap makinesi, envanter, Esc. Sonuç:

### D8 — Akış (wait/start) oyun deneyleri W1–W5

**Ne değişti:** `wait`/`start` oyunda kısmen çalıştı; `wait 1 day`'in 6 saat erken bitmesi düzeltildi, oyunda doğrulanması hâlâ açık.

1. **W1 Görevde oyun saati:** 60 sn bekle, saat ilerliyor mu? Sonuç:
2. **W2 Haritada basit tetik:** aralık 0 tetik sayacı duraklamada/menüde sayıyor mu? Sonuç:
3. **W3 Kare maliyeti:** aralık 0, 16×5 durumla FPS düşüşü >%2 mi? Sonuç:
4. **W4 Kayıt/kalan süre:** `wait 2 days` bekleyen kaydı (a) aynı derlemeyle (b) değişmiş derlemeyle aç. Sonuç:
5. **W5 Baştan oynama:** köyde sahne başında `numpad_6` "Babayla veda" → görevden çık-gir, baştan oynar mı? Sonuç:

### B3.6 — Betik numarası değişkende: dolaylı çağrı deneyi (B-fnv, 2 dk)

**Ne değişti:** Bir fonksiyonu "değer" olarak saklayıp değişken üzerinden çağırabilmek için motorun şu soruya cevabı lazım: betik numarası bir değişkenin içinde durursa motor onu çağrıda kabul ediyor mu? Küçük deneme modu bunu soruyor. Kurmak için proje klasöründe bir kez şunu çalıştır: `cargo run -q -p uw_cli --bin uw -- build examples/probes/fn_value`, sonra launcher'da **fn_value** modunu seçip **yeni oyun** aç.

1. Praven sokağı gibi bir sahneye gir (haritada değil, sokakta/denizde), **Q** tuşuna bas. Ekranda üst üste beş satır çıkmalı:
   1. `UW B-fnv: starting`
   2. `UW B-fnv: target ran, 21 doubled is 42` (kontrol çağrısı: hedef adıyla çağrıldı)
   3. `UW B-fnv: direct call returned 42 (expected 42)`
   4. `UW B-fnv: target ran, 21 doubled is 42` (**aynı satır ikinci kez** — değişkendeki numarayla çağrı hedefe ulaştı)
   5. `UW B-fnv: indirect call finished`

**Beklenen:** 4. satır da çıkarsa motor değişkendeki betik numarasını kabul ediyor → fonksiyon değeri dolaylı çağrıyla yapılabilecek. 1–3 ve 5 çıkıp 4. satır çıkmazsa (ya da oyun tam o anda script hatasıyla durursa) motor kabul etmiyor → fonksiyon değeri yalnız `inline`/derleme zamanı `const` olabilecek. Hiçbir satır çıkmazsa sahnede değilsin ya da mod seçili değil; sokakta tekrar dene.

- **Sonuç:**

### Veda sahnesi — baba ile köyde (2026-12-10, oyunda henüz denenmedi)

**Ne değişti:** Köy sahnesinde baba ile veda sahnesi eklendi. Babanın sahneye gelişi, kameranın ona bakışı, akışın yarım kalması ve kaydedip yükleme sonrası hâli oyunda doğrulanacak.

1. **`game.visitor(…, dna="")` boş dna:** (a) Baba, boş dna ile sahnede doğru yüzle doğuyor mu? (b) Oyun çökmeden (no-crash) açılıyor mu? Sonuç:
2. **`VISIT_ENTRY = 11` varsayımı:** (a) `VISIT_ENTRY = 11` doğru mu? (b) `village_center`'da `mtef_visitor_source` giriş numarası 11 mi? Sonuç:
3. **Baba doğuyor, bulunuyor ve kamera:** (a) Baba gerçekten doğuyor mu? (b) `_find` onu bulup akışı başlatıyor mu? (c) Kamera baba önüne mi bakıyor? Sonuç:
4. **Yarım bırakma:** (a) Sahne ortasında Tab ile çıkınca akış iptal oluyor mu? (b) Sonraki girişte veda baştan oynuyor mu? (c) Baba ölürse akış iptal oluyor mu? Sonuç:
5. **Kaydet/yükle sonrası:** (a) Yay envanterde duruyor mu? (b) `said_goodbye` kalıcı mı? (c) Sahne tekrarlanmıyor mu? Sonuç:

### BRF görsel kontrolü — mesh/doku ekranda doğru mu (2026-12-10, oyunda henüz denenmedi)

**Ne değişti:** BRF ile gelen mesh/dokunun oyunda görünmesi ve dokunun dikey yönü doğrulanacak.

1. **Mesh ve doku görünmesi:** (a) Mesh ekranda görünüyor mu? (b) Doku mesh'e kaplanmış görünüyor mu? Sonuç:
2. **Dikey doku yönü:** Dikey doku yönü doğru mu (`1−v` flip)? Ekran görüntüsüyle (screenshot) doğrula: doku ters/yukarı-aşağı dönmüş görünüyor mu? Sonuç:

### Yoldaş partisi tek başına yürüyor mu — prob denemesi (prob yazıldı: `examples/probes/party_ai`; lowering olumlu, yürüme oyunda henüz denenmedi) (2026-12-10)

**Ne değişti:** UW ile gönderilen yoldaş partisinin oyuncusuz yürümesi denenecek (W8-38 L1). Prob yazıldı (`examples/probes/party_ai`): gönderme lowering ve golden'da kanıtlı; oyunda yürümesi aşağıdaki maddelerle denenecek. Kurulum: prob projesini `uw build` ile derleyip kur, oyunu prob moduyla aç.

1. **Gönderme ve yürüme:** (a) Yoldaş partisi tek başına hedefe doğru yürüyor mu? (b) Oyuncu yanında değilken de yürümeye devam ediyor mu? (c) Parti durup takılıyor mu, yoksa yolu buluyor mu? Sonuç:
2. **Varış tespiti:** (a) Parti hedefe varınca duruyor mu? (b) Varış ekranda bir yazıyla belli oluyor mu? (c) Varış hiç belli olmadan parti hedefi geçip gidiyor mu? Sonuç:
3. **Geri dönüş:** (a) Varıştan sonra parti geri dönüyor mu? (b) Oyuncunun yanına mı, başlangıç yerine mi dönüyor? Sonuç:
4. **Yükün hıza etkisi:** (a) Parti ağır yük taşıyınca belirgin yavaşlıyor mu? (b) Yük hafifleyince hızı eski hâline dönüyor mu? Sonuç:
5. **Yolculuk ortasında kaydet/yükle:** (a) Parti yoldayken kaydedip yükleyince yolculuk kaldığı yerden sürüyor mu? (b) Parti kayboluyor mu, yanlış yere mi gidiyor? (c) Varış durumu bozuluyor mu (örn. varmamışken varmış gibi sayıyor mu)? Sonuç:

### Şirket talimi ve sözleşme son tarihi — kaydet/yükle sonrası zamanlı akış (2026-12-10, oyunda henüz denenmedi)

**Ne değişti:** `company` modunda zamanlı `after` akışları (kamp talimi, sözleşme son tarihleri) artık akış tutamacı (`flow`) ile tutuluyor ve `.cancel()` ile iptal edilebiliyor. Kaydet-yükle sonrası bekleyen sürenin ne yaptığı oyunda doğrulanacak: doğru zamanda ateşlemesi de, belgeli bir iptal de olabilir; hangisi olursa Sonuç satırına olduğu gibi yaz.

1. **Bekleyen talim kaydet/yükle:** (a) Talim sürerken kaydet-yükle yapınca talim doğru zamanda bitiyor mu? (b) Yoksa hiç bitmiyor mu, ya da yükler yüklemez hemen mi bitiyor? Sonuç:
2. **Sözleşme son tarihi kaydet/yükle:** (a) Son tarih dolmadan önce kaydet-yükle yapınca süre dolunca sözleşme doğru zamanda düşüyor mu (örn. son tarih yazısı ve bedeli çıkıyor mu)? (b) Süre hiç dolmuyor mu, ya da kaybolup sözleşme sonsuza kadar açık mı kalıyor? Sonuç:
3. **Yükleme sonrası iptal:** (a) Kaydet-yükle sonrası iptal (talimi vazgeçirme, sözleşmeyi yırtma) yine çalışıyor mu? (b) İptal hem ekran yazısını hem bekleyen süreyi durduruyor mu? Sonuç:

### alex ekran yazıları hayatta kalıyor mu — envanter/diyalog ve sinematik başlığı (2026-12-10, oyunda henüz denenmedi)

**Ne değişti:** alex'te dayanıklılık çubuğu (stamina) ve gizlilik (stealth) yazıları artık Native sunumuyla canlı tutuluyor (keep-alive). Envanter/diyalog açılıp kapanınca geri gelmeleri ve sinematik (cinema) bölüm başlığının çekimin üstünde görünmesi denenecek.

1. **Envanter aç/kapa:** (a) Envanter açıkken dayanıklılık çubuğu ve gizlilik yazısı ekranda kalıyor mu? (b) Envanter kapanınca ikisi de geri geliyor mu? (c) Çubuk kapanış sonrası doğru sayıyı gösteriyor mu, yoksa eski değerde takılı mı kalıyor? Sonuç:
2. **Diyalog aç/kapa:** (a) Diyalog sırasında çubuk ve yazılar ekranda kalıyor mu? (b) Diyalog bitince geri geliyorlar mı? (c) Aynı yazı iki kez üst üste çıkıyor mu? Sonuç:
3. **Sinematik bölüm başlığı:** Sahnede numpad 3 ile sinematiği başlat. (a) Bölüm başlığı çekimin üstünde görünüyor mu? (b) Başlık okunacak kadar durup çekim bitince kayboluyor mu? (c) Çekim bitince dayanıklılık çubuğu ve gizlilik yazıları geri geliyor mu? Sonuç:

### Kayıt numaraları ekranda doğru mu — alex hikaye ve hesap makinesi görsel kontrolü (2026-12-10, oyunda henüz denenmedi)

**Ne değişti:** Derleyicinin yazmaç (register) numaraları yeniden numaralandırıldı (27 altın örnekte sayı değişti). Bu numaralar pencerelere yazılırken yazılar bozuluyor mu diye alex hikaye yazı ekranlarında ve hesap makinesinde gözle kontrol edilecek.

1. **Hikaye yazı ekranları:** (a) Yazılarda bozuk ya da eksik karakter, yanlış yerde sayı veya kaymış metin var mı? (b) Sayıların göründüğü yerlerde doğru sayılar mı yazıyor? Sonuç:
2. **Hesap makinesi ekranı:** (a) Düğmeler ve sayılar doğru görünüyor mu? (b) Hesap yaparken sonuç doğru yazılıyor mu, ekranda eski sayı takılı kalıyor mu? Sonuç:
3. **Uzun oturum ve çok kayıt/yükleme sonrası:** (a) Uzun oynayıp birkaç kez kaydet-yükle yaptıktan sonra yazılarda bozulma çıkıyor mu? (b) Bozulma yalnız belli bir ekranda mı, her yerde mi? Sonuç:

### C-ui — İki ekran yazısı aynı anda duruyor mu (2 dk, 2026-12-10, oyunda henüz denenmedi)

**Ne değişti:** Ekranda sürekli duran iki yazı/çubuk artık iki ayrı ekran olarak açılıyor: sol altta dayanıklılık çubuğu ve sol üstte kişi sayısı ("Friends: … Foes: …"). İkisi de oyunun kendi ekranlarını kapatmadan üstünde durması gereken yazılar. Motor bunları aynı anda gösterip gösteremeyeceği henüz bilinmiyor; bu deneme onu soruyor. Kurmak için proje klasöründe bir kez `cargo run -q -p uw_cli --bin uw -- build examples/alex` çalıştır, sonra Warband launcher'ında **alex** modunu seçip **yeni oyun** aç.

1. **İki yazı aynı anda:** Bir sahneye gir (kasaba sokağı gibi, haritada değil). (a) Sol alttaki dayanıklılık çubuğu ("Stamina: …" yazısıyla) ile sol üstteki kişi sayısı yazısı **aynı anda ve sabit** görünüyor mu? (b) Yoksa yalnız biri mi görünüyor, ya da ikisi titreyerek yer değiştiriyor mu? Sonuç: (a) … (b) …

**Beklenen:** (a) İkisi de aynı anda, titremeden duruyorsa motor iki ekranı birlikte gösterebiliyor demektir; her çubuk kendi ekranını taşıyabilir. (b) Yalnız biri görünüyorsa ya da titreme varsa motor aynı anda tek ekran gösteriyor demektir; çubuklar tek ekranda toplanmalı. İkisi de çıkmazsa (sahnede değilsin ya da mod seçili değil) sahnede tekrar dene.

- **Sonuç:**

### Görev sayması görevden çıkınca + haritada gün bekleme (SAL-A14, 2026-12-10, oyunda henüz denenmedi)

**Ne değişti:** Görev saatine bağlı akışlar artık görev-bağımlı: görev bitince haritadaki ilk turda iptal ediliyorlar; haritadaki akışlar aralık-0 tetikle her harita turunda adımlanıyor ve gün beklemesinin vadesi "sayaç ile günün saati büyüğü" alınıyor (eski 6 saat erken bitme). Kurmak için bir kez `cargo run -q -p uw_cli --bin uw -- build examples/probes/wait_probe` çalıştır, launcher'da **wait_probe** modunu seçip **yeni oyun** aç. Bir sahneye (köy/sokak) gir, **K** tuşuna bas: "UW wait: 1 of 3" çıkmalı.

1. **Görevden çıkınca yarım kalma:** İlk satır çıkar çıkmaz **Tab** ile sahneden çık, haritada ~10 sn bekle. (a) "2 of 3" / "3 of 3" haritada **çıkmamalı** (sayma iptal). (b) Sahneye geri girip tekrar **K** basarsan sayma **1'den baştan** başlamalı. Sonuç:
2. **Görev içinde vadesinde bitme:** Sahnede **K**'ya basıp bekle. "1 of 3", "2 of 3", "3 of 3" satırları yaklaşık **2 saniye arayla** gelmeli, sonra "one day starts at hour …" çıkmalı. Sonuç:
3. **Haritada bir gün bekleme:** "one day starts at hour …" satırından sonra kampta bekleyerek bir gün ilerlet. **Beklenen:** "24 hours passed, time of day 6" satırı çıkmalı — 18/30 gibi erken/geç sayı da, hiç çıkmaması da yanlış. Sonuç:

**Beklenen:** 1'de iptal+baştan başlama, 2'de 2 sn aralıklı üç satır, 3'te tam 24 saat sonrası "time of day 6" satırı.

- **Sonuç:**

### S1 eski kayıt deneyi — yeni alan + liste eklenmiş derleme eski kaydı açıyor mu (SAL-E02, 2026-12-10, oyunda henüz denenmedi)

**Ne değişti:** Derleyici artık, kilitte kayıt şeması numarası varsa (`slots.lock` `[schema] save_schema`), yeni oyun başında o numarayı `$uw_save_schema` değişkenine yazıyor. Ekranda görünen fark yok; denenen şey kaydın kendisi: **yeni alan + yeni liste eklenmiş derleme, eski kaydı bozmadan açabiliyor mu?** (CHECKUP madde 16'nın hazır kartıdır; `var ziyaret = 0` + `var gunler: list[4]` ekleme adımı burada adım adım yazılı.)

1. **Derle (v1) + yeni oyun + kaydet:** `cargo run -q -p uw_cli --bin uw -- build examples/merchant` çalıştır; launcher'da **merchant** seç, yeni oyun aç, Praven arka sokağı mesajını ("bir hesap defteri ve 140 dinar") gör, **yeni** kayıt oluşturup adını `S1 v1` yaz. Sonuç:
2. **Oyundan çık, iki satır ekle:** `examples/merchant/main.uw` sonuna `var ziyaret = 0` ve `var gunler: list[4]` ekle, aynı komutla tekrar derle (hata çıkarsa metnini aynen yaz). Sonuç:
3. **Eski kaydı yükle:** merchant → `S1 v1` kaydını yükle. (a) Kayıt çökmeden açıldı mı? (b) Aren adı, artmış özellikler ve dinar v1'dekiyle aynı duruyor mu? (c) Yeni eklenenler oyunu bozdu mu? (d) `uw log` çıktısında `SCRIPT ERROR` var mı? Sonuç:

**Beklenen:** (a) evet, (b) aynı, (c) hayır, (d) yok. Farklı bir şey görürsen olduğu gibi yaz; bozuk değer, donma, hata metni — hepsi kanıt.

- **Sonuç:**

### I1 — Boş taban oyun deneyi (2026-12-11, oyunda henüz denenmedi)

**Ne değişti:** Boş tabanlı proje artık Native tabloları yerine tohumlarla başlıyor (strings, skills, factions, items, troops, parties, party_templates, menus, mission_templates, scenes, presentations, dialogs, animations + kalan basit tablolar). Derleme yeşil; oyunda hiç denenmedi. Bu paket tek tek soruyor: açılır mı, isimler görünür mü, kervan yürür mü?
Kurmak: önce bir kez `cargo run -q -p uw_cli --bin uw -- build examples/merchant` (kervan + defter için), sonra boş taban için: `uw new <bir klasör> --empty` ile iskeleti aç, `main.uw` içine şunu yaz: `on game.start { player.add_gold(300) display.message("bos taban: merhaba") }`, `uw build <klasör>` çalıştır. İkisinde de launcher'da ilgili modu seçip **yeni oyun** aç.

**Ajan doğrulaması (2026-12-12, oyun oynanmadı):** Kurmak adımları geçici kopyalarda koşuldu — `uw new --empty` iskeleti + yukarıdaki tek satırlık parçacık olduğu gibi derlendi ve kit 32 dosya üretti (çıkış 0); `examples/merchant` kopyası da derlemeden yeşil geçti. Boş taban derlemesinde kit iki uyarı verdi (`script_npc_morale` ve `script_reduce_companion_morale_for_clash` bulunamadı) — oyunda açılış davranışı bu yüzden zaten soruluyor. İlk derlemeler birkaç dakika sürebilir.

1. **Boş taban açılır mı:** Boş taban moduyla yeni oyun aç. (a) Oyun takılmadan karakter ekranından haritaya geçiyor mu? (b) Ekranda "bos taban: merhaba" ve 300 dinar var mı? Sonuç:
2. **Kendi asker ve eşyan görünür mü:** merchant'ta kasaba menüsünden **Lonca kervanını yola çıkar** (100 dinar). (a) Kervan haritada görünür bir parti olarak çıkıyor mu? (b) Envanterde kervan kâtibi/ekip izi var mı? Sonuç:
3. **Kervan yürür mü:** Haritada bekle, kervanın hedef şehre doğru ilerlediğini izle. (a) İlerliyor mu yoksa yerinde mi duruyor? (b) Varışta "Kervan … şehrine vardı" mesajı ve dönüşte ödeme mesajı geliyor mu? (c) Kervan geri dönüp kayboluyor mu? Sonuç:
4. **Kayıt yükleme:** Kervan yoldayken kaydet, oyundan çık, kaydı yükle. (a) Oyun açılıyor ve kervan seferi sürüyor mu? (b) Dinar/defter değerleri kaldığın yerdekiyle aynı mı? Sonuç:
5. **Konuşma pilotları:** Herhangi bir lordla konuş. (a) Konuşma açılıp satırlar ilerliyor mu (pilot satır metinleri görünür mü)? (b) Konuşma sonunda oyuna dönebiliyor musun? Sonuç:
6. **Animasyon pilotu:** Bir sahneye gir, yürüyüş/dövüş animasyonu var mı, donuk duruş mu var yaz. Sonuç:

**Beklenen:** 1'de açılış+mesaj, 2'de kervan görünür, 3'te ilerleme+varış+ödeme, 4'te kayıt bozulmaz, 5'te konuşma ilerler (metinler pilot olabilir), 6'da animasyon yoksa "donuk" yaz — hepsi kanıt, yanlış da doğru da yazılır.

- **Sonuç:**

---

## UW Studio açık hatalar ve eksikler (2026-12-15 sahip bildirimi — sonraki oturum ilk iş)

- **[KRİTİK BUG] Sahte "kaydedilmemiş değişiklik var" uyarısı:** Kullanıcı hiçbir dosya/kayıt düzenlemediği halde her seferinde kaydedilmemiş değişiklik var uyarısı çıkıyor. Kök neden kontrol edilecek: `studio/src/store.tsx` (`dirtyPaths`/`registerGuard`), `studio/src/panels/editor/index.tsx` (Monaco `setValue` + CRLF/LF -> `onDidChangeModelContent`), `studio/src/panels/tables/index.tsx`, `studio/src/panels/team/index.tsx`, `studio/src/panels/map/index.tsx`.
- **Genel durum:** Studio hâlâ hatalarla dolu ve eksik; sonraki oturumda sahte dirty bug'ı kapatıldıktan sonra kalan hatalar ve eksik akışlar tek tek tespit edilip düzeltilecek.

<sub>Ajanlar için: yeni deneme biçimi: numaralı başlık (ne ve hangi tuş) · "Ne değişti" · "Beklenen:" · boş **Sonuç:**
satırı. Yalnız tuş ve ekranda görüneni yaz; ajan terimi kullanma; deneme mümkünse tek adım. Oyun bulgusu önce
sınıflanır (KARARNAMELER): [mikro] sınav kodu, [makro] dil/derleyici.</sub>
