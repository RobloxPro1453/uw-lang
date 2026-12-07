# Oyunda denenecekler

**Bu sayfa soru sormuyor.** Burada senin oyunda deneyeceğin şeylerin listesi var. Her maddeyi dene, altındaki

**Sonuç:** satırına ne gördüğünü yaz. Bu kadar. Sonuçları bir sonraki oturum okuyup işler.

## Başlamadan önce

1. Warband launcher'ında **alex** modunu seç (29 Kasım gecesi 5. kez kuruldu).
2. **Yeni oyun** aç. Eski, önemli bir kaydını kullanma: bugünkü derleyicide kaydı bozabilen bilinen bir hata var
       (yol haritasının ilk kod durağı A0'da düzelecek; değirmen de bu hatadan, aşağıda).
3. Karakter yaratma ekranı ve yüz editörü yine çıkacak; bu biliniyor (aşağıda "Henüz düzelmeyenler" 1). Geç ve oyuna gir.
4. Bir tuş oyunun kendi kısayoluyla çakışırsa sonuç satırına "tuş çakıştı" yaz, yeter.
5. Bir madde birden çok soru soruyorsa (a), (b) diye ayrıldı: her birine ayrı cevap yaz. Deneyemediğine "denemedim" yaz.

> Denenmiş ve sonucu yazılmış deneyler (2026-12-06 `override` 1–3, karakter ekranı 1–4, motorun gizli kancaları,
> Free Company 3. tur, `log_probe` ve `--debug`) sözcüğü sözcüğüne `docs/arsiv/checkup-2026-12.md`'de; çıkan kalıcı
> sonuçlar `docs/KNOWLEDGE.md`'de. Bu sayfada yalnız denenecekler ve açık kalanlar durur.

## E11 — `override` menü denemesi (2026-12-06, oyunda henüz denenmedi)

Küçük bir deneme modu. Kurmak için proje klasöründe bir kez şunu çalıştır: `cargo run -q -p uw_cli --bin uw -- build examples/probes/override_menu_probe`, sonra Warband launcher'ında bu modu seçip **yeni oyun** aç. Dünya haritasında **Kamp** düğmesine bas.
1. Başlık **"UW override: a quiet camp. What now?"** olmalı ve kamp resmi hâlâ görünmeli.
2. Ekranda **"UW override: the camp menu opened (after Native)"** yazısı çıkmalı.
3. **"Wait here for some time."** seçeneği olmamalı.
4. **"Resume travelling."** yerine **"UW override: break camp and ride on."** yazmalı; ona basınca yolculuk sürmeli ve **"UW override: Native's resume ran (after Native)"** yazısı çıkmalı.
- **Sonuç:**

## Override metin cevabı ve uw log notu denemesi (2026-12-06, oyunda henüz denenmedi)

1. **Override metin cevabı denemesi:** `override_probe` kurulu. Launcher'da `override_probe`'u seç, yeni oyun aç, **I** tuşuyla envanteri aç. Altınını **"N UW denars"** diye görmelisin. Tüccarda 100'den ucuz bir eşyanın fiyatı hâlâ **"N denars"** yazmalı.
- **Sonuç:**
2. **`uw log` tuzak notu denemesi:** Bir oyun oturumundan sonra `uw log` çalıştır. SCRIPT ERROR satırlarının altında **"kit trap"** notu çıkıyor mu, işlem adı doğru mu bak (opcode çözümü gerçek günlükte henüz doğrulanmadı).
- **Sonuç:**

## D — `wait` denemesi (2026-12-07)

Oyunda çalıştı (sahibi): sahnede 2 saniye arayla sayma; K ile durdurma; haritada `wait 1 day`, kaydet-yükle sonrası da. Durdurma yazısı bir sonraki sayının zamanında çıktı: deneme kodu bayrağa beklemeden sonra bakıyordu, `cancel()` ile anında oldu (mod kodu, dil hatası değil).

**`wait 1 day` 6 saat erken bitti → düzeltildi, oyunda doğrulanacak.** Ölçüm (sahibi, yeni oyun): "starts at hour 0, time of day 6" → "24 hours passed, time of day 0". Derleyici artık sayaç ile günün saatinin büyüğünü alıyor (KNOWLEDGE "Saat sayacı").
1. `wait_probe`'u yeniden kur, yeni oyun aç, bir sahnede **K**, sonra kampta bekle. İki satırda da **time of day 6** yazmalı. ("hours passed" 30 yazabilir: o satır motorun ham sayacını gösterir.)
- **Sonuç:**

## Tüccar modu denemesi (2026-12-07, oyunda henüz denenmedi)

1. `cargo run -q -p uw_cli --bin uw -- build examples/merchant` ile kur, yeni oyun aç, Praven'in şehir menüsünde **"Lonca defteri ve mühürlü seferler"** seçeneğine bas. Defter açılmalı ve **"Praven → Suno: yağ testisi (40 dinar)"** seçeneği görünmeli.
- **Sonuç:**

## Henüz düzelmeyenler (tekrar deneme gerekmez)

### Örnek: `ui_probe` ekranı açılıyor ama düzeni kötü (2026-12-07, sahibi denedi)

Ekran açıldı; yazılar ve düğmeler iç içe giriyor, açılır liste çalışıyor ama gri durduğu için çalışmıyor gibi görünüyor. Yerleşim ve renkler `examples/probes/ui_probe/main.uw` içinde elden geçecek (gri görünümün nedeni henüz bilinmiyor).


### ~~Derleyici: `game.character_level(troop)` yazılamıyor~~ (2026-12-06; düzeldi: `game.character_level(troop.player)` ve `player.character_level` yazılıyor, test `crates/uw_core/tests/foreign_getters.rs`)

- `game.character_level(troop)` yazılamıyor ("unknown property"): kitin `store_character_level` işlemi `game` öznesinde ve nesne parametresi alıyor; `game.attribute_level(troop, ca.x)` çalışıyor ama bu çalışmıyor. Genel kural düzeltilecek.

### Derleyici: CodeRabbit'in ertelenen bulguları (2026-12-07, büyük birleştirme; oyunda denenecek bir şey yok)

- `lower/events.rs`: ilk `wait`'inden önce kendini iptal edip (`f.cancel_all()`) kendini başlatan olayı yayan akış sonsuza dek kendini çağırır; döngü denetimi akışları atladığı için derleme hatası çıkmaz.
- `lower/expr.rs`: `const RENK = #FF0000` bit işleminde (`RENK | x`) ham renk değil UW sayısı sayılır.
- `lower/class.rs`: `--debug` serbest örnek uyarısı metin ve liste alanlarında yok; konum alanında dört kez basar.
- `lower/items.rs`: `override script.Game_X` büyük harfle yazılırsa parametre türleri kitten gelmez.
- `native_guard.rs`: `ad#x` gibi sayı olmayan ek (`uw view menu.camp#x`) hata yerine ilk kaydı gösterir.
- `uw_check`: `override` ya da kopya kayıtta bir listenin eleman sayısı değiştirilemez (`same_shape`); hata verir, bozmaz.
- CodeRabbit'in ikinci turu (düzeltme commit'leri) depo bağlamı bulunamadığı için yarım kaldı; `uw_decomp` ve `merchant` sonucu beklenmedi.
- `uw build-project --atlas`: verilen atlasın kitle aynı olduğu denetlenmez.

### Derleyici: CodeRabbit'in ertelenen bulguları (2026-12-06, C1.4 / C3.3 düzeltme turu; oyunda denenecek bir şey yok)

Düzeltilenler: `uw rename module` başka dosyanın üstüne yazmıyor, geçici kilit yalnız yeni dosya olarak açılıyor, eski kilitte elle yeniden adlandırma derlemeyi durduruyor, `Camp(a(), b())` metinleri birbirini ezmiyor. 2 inceleme turu doldu, kalanlar:
- `uw rename module` taşımasında, dosya bağlandıktan sonra bir editör aynı anda kaynağı kaydederse çok kısa bir an kalıyor (içerik karşılaştırılıyor ama silme ile arasında an var). Tam çözüm: işletim sisteminin "üstüne yazmadan taşı" çağrısı (Windows MoveFileEx bayraksız, Linux renameat2).
- Aynı anda iki `uw rename module` çalışırsa ikincisi birincinin kaydını düşürebilir: kilidi okumadan önce süreçler arası kilit gerekiyor.
- Eski kilitte `features/a_b.uw` → `features/a.uw` adlandırması kaçabilir: `uwlist_a_b_…` adı `a` dosyasına da uyuyor (dosya adında `_` belirsizliği).
- Kurucu: satır artık değerlerden önce alınıyor. Bir değer eski bir tutamaçla aynı satırın metnini okursa yeni metni görür (`Camp(label = "yeni", copy = eski.label)`); bir değer satır boşaltırsa (`max 1` doluyken) kurucu yine `none` verir. İkisi de seyrek; metinleri satır yerine geçici bir yerde tutmak çözer.


### Derleyici: CodeRabbit'in bıraktığı küçük bulgular (2026-12-05; oyunda denenecek bir şey yok)

- `inline fn` gövdesindeki bir hata, fonksiyonun yazıldığı dosya yerine çağıran dosyanın adıyla gösteriliyor (satır doğru).
- `every count when …` gibi süre adı `count` olan bir sabitle `when` birleşince toplama ifadesi (`count x in …`) sanılabilir.
- `when` içinde iç içe `when` testi iki koşulun da aynı dinleyiciyi koruduğunu ayrı ayrı denetlemiyor (yalnız ikisinin var olduğunu).
- (`call.script(<sayı>)` kit çökmesi 2026-12-05'te düzeldi: sayı önce bir yerele konuyor.)

### Derleyici: kitin `global.current_town` gibi değerleri türsüz (2026-12-05, README örneği yazılırken bulundu)

- `global.current_town.mill` "unknown name" veriyor; aynı değer `fn has_mill(v: party)` parametresine verilince `v.mill` çalışıyor.
    Kitin küresel değişkenleri tür taşımıyor (hangi tabloyu tuttuğu bilinmiyor). Makro, küçük: B'nin tür işinde ele alınmalı

    (kitten tür çıkarımı ya da `global.current_town as party`). Oyunda denenecek bir şey yok.

### Derleyici: CodeRabbit'in ertelenen bulguları (2026-12-05, B2.7/B3 birleştirmesi; oyunda denenecek bir şey yok)

Düzeltilenler: `sum - 1` artık çıkarma; iç içe `let t` dış `t`'yi ezmiyor; `while` içindeki `return (a, b)`. Kalanlar (kenar durum ya da eskiden beri var):

- `for i` sayacı `:i_n` adını alıyor; modcu `i_n` adlı bir değişken de yazarsa ikisi çakışır (eskiden beri, B3 öncesi).
- Demet döndüren bir fonksiyonun her yolu demet döndürmeli denetimi yok (tek değerli fonksiyonlarda da yok); `return (troop, 2)` türleri bildirilen türle karşılaştırılmıyor.
- Bit işlemleri ve `+ - * /`: sol taraf, sağ taraftaki bir fonksiyon çağrısı onu değiştirirse yeni değeri okur (eskiden beri, tüm aritmetikte).
- `count i in 0..3 << 1`, `sum (i+1) * 2 for …`, `50% for`, `while count max …` gibi ayrıştırma kenarları; `<<` taşma denetimi; doğru/yanlış değerin `sum`'a girmesi; kit'in konum sonucu bulunamazsa tanımsız kalması.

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

<sub>Ajanlar için: yeni deneme biçimi: numaralı başlık (ne ve hangi tuş) · "Ne değişti" · "Beklenen:" · boş **Sonuç:**
satırı. Yalnız tuş ve ekranda görüneni yaz; ajan terimi kullanma; deneme mümkünse tek adım. Oyun bulgusu önce
sınıflanır (KARARNAMELER): [mikro] sınav kodu, [makro] dil/derleyici.</sub>
