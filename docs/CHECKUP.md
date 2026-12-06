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

## `override` 3. deneme: ücret (2026-12-06, denendi: ÇALIŞTI — asker 1, kahraman 0, toplam doğru)

2. denemede herkes 0 aldı: derleyici türü yazılmamış `troop`'u sayı sanıp bölüyordu, her asker "sen" oluyordu. Düzeldi
(tür artık kitin kendi açıklamasından geliyor). Mod yeniden kuruldu: **override_probe**, yeni oyun.
1. **P** → askerlere tıklayınca ücret **1**, sana ve yoldaşlara **0** mı? Sağ alttaki **haftalık** toplam asker sayın kadar mı?

- **Sonuç:  evet düzgün çalışıyor gordugum kadarıyla**

## `override` 2. deneme: haftalık toplam (2026-12-06, denendi: herkes 0 → derleyici hatası bulundu, düzeldi; 3. deneme aşağıda)

Toplam ücret 1000 ile çarpılıyordu (derleyici hatası, düzeldi). Deneme kodu da artık seni ve yoldaşlarını saymıyor.
Mod yeniden kuruldu: **override_probe**, yeni oyun.
1. **P** → sağ alttaki **haftalık** toplam, **asker sayın kadar** mı (7 askerle 7)?

- **Sonuç:   maaş 0 dinar diyo bu sefer her birime o yzuden yazmıyo toplam maaş göremedim**

## Native'i adıyla değiştirmek: `override` (2026-12-06, denendi: asker başı 1 ✓, sarma ✓; toplam ×1000 çıktı → düzeltildi, 2. deneme aşağıda)

Dilin yeni büyük yeteneği: Native'in bir betiğini adıyla değiştirmek ya da araya girmek. Mod kuruldu: **override_probe**, **yeni oyun** (karakter yaratmayı normal geç).
1. **P** (parti ekranı) → askerlerin **haftalık ücreti** her asker için **1** mi görünüyor (sağ altta toplam ücret, asker sayısı kadar)?
2. Haritada bir partiye (haydut, tüccar) **tıklayıp yaklaş** → karşılaşma menüsü açılırken sol altta önce **"encounter #1 starts (before Native)"**, sonra **"Native's encounter code ran (after Native)"** yazıyor mu? Karşılaşma menüsü **normal** çalışıyor mu (saldır / ayrıl)?

- **Sonuç:   bilirklere tıklayınca haftalık ucret 1 dinar yazıyo ama parti ekranında sağ alttaki özette (moral, para, haftalık yazan yer) aftalık dinar 8000 diyor (7 asker+ ben varken) snra denemek için 4 asker daha aldım (11 asker + ben olduk) bu sefer de 12000 diyor sasnırım 1000 ile çarpıyor ve beni de sayıyor nedense haftalık butceden eksiltiyor beni de normalde olmaması lazım ben birlik değilim kendimim yani<br><br>haydutlara yaklaştım evet yazıyo oyle şeyler #3 filan bişeyler yazdı iki tane after bilmemne filan da yazdı 2 satır bieşy yazdı tam okuymaadım ama yazdı köylere filan da menusune girince oluyo onlar da parti sayılıyo sanırım, diğer şeyler aynı diyalogları filan bi farklılık goormedim**

## Karakter ekranı 4. deneme: kendi ekranımız (2026-12-06, denendi: ÇALIŞTI — statlar doğru, Esc kapatıyor, C yeniden açıyor; görünüş çıplak)

Motorun karakter ekranı menüden açılmıyor (3 yol denendi). Genel yol: C'yi engelleyip kendi ekranımızı göstermek.
Mod kuruldu: **start_probe**, **yeni oyun**.
1. Haritada **C** → sol üstte adın (steve), **STR/AGI/INT/CHA** sayıları, **Gold** ve **XP** yazan bir ekran çıkıyor mu? Sayılar doğru mu (STR 3 eklenmişti)?
2. **Esc** → ekran kapanıp haritaya dönüyor mu? Sonra tekrar C çalışıyor mu?
    - **Sonuç:  evet çıkıyor ama arkaplanı filan yok, str 7 agi 7 int 5 chr 6, gold 300 xp 124, diyor yani ui çok kotu ama yazıyo escyebasıncakapanıyo cye basınca geri açılıyo**

### Derleyici notu (oyunda denenecek bir şey yok)
- `game.character_level(troop)` yazılamıyor ("unknown property"): kitin `store_character_level` işlemi `game` öznesinde ve nesne parametresi alıyor; `game.attribute_level(troop, ca.x)` çalışıyor ama bu çalışmıyor. Genel kural düzeltilecek.

## Karakter ekranı 3. deneme: kendi isteğimizi geçiriyoruz (2026-12-06, denendi: yazı çıkmadı, yine takıldı → kanca sorulmuyor)

Tahmin: ekranı açma işlemi önce yine C kancasına soruyor, biz de kendimizi engelliyorduk. Şimdi kendi isteğimiz geçiyor.
Mod kuruldu: **start_probe**, **yeni oyun**.
1. Haritada **C** → bizim menü açılır → **"View character (our call)"** → ekranda **"our own request, letting it through"** yazıyor mu? Ardından **normal karakter ekranı** mı, **karakter yaratma** mı, **hiçbir şey** mi?
2. Ekrandan çıkınca oyun takılı kalıyor mu, haritaya dönebiliyor musun?
3. Haritada **Kamp** → **"UW: view character (our call)"** → aynı sorular.

- **Sonuç:  yine aynı, vie character basınca bir log da çıkmadı sol altta direkt butonlara basınca hiçbişey olmuyo geri de çıkamıyoruz mape don butonu da işe yaramadığı için view cahractere bastıktan sonra**

## Karakter ekranını kendimiz açabilir miyiz? (2026-12-06, denendi: menü açıldı; "view character" sonrası menü takıldı)

C artık her zaman engelleniyor ve bizim menümüze atlıyor. Mod kuruldu: **start_probe**, **yeni oyun**.
1. Haritada **C** → "C blocked, jumping to our menu" yazar. **Bizim menü** ("our character menu") açıldı mı?
2. Açıldıysa **"View character (our call)"** → **normal karakter ekranı** mı (statlar, Steve) yoksa **karakter yaratma** mı?
3. Haritada **Kamp** düğmesi → **"UW: view character (our call)"** → yine: normal ekran mı, yaratma mı?

- **Sonuç:  ilk basışta bizim menumuz açıldı, back to map dedim geri c bastım duzgun açıldı geri, sonra view character our call a bastım ama bişey olmadı, back to map da çalışmadı ondan sonra yani o ekarnda kaldık sonsuza dek tuara basılıyo ama bişey olmuyo, oyun donmadı yani ama tuşlara basınca bişey olmuyodu**

## Karakter yaratmasız başlangıç: C artık bizde (2026-12-06, denendi: engelleme çalışıyor; kancadan ekran açılmıyor; motorun yolu yaratmayı geri getiriyor)

Steve denemesinde haritaya doğrudan geçiyorduk ama C'ye basınca karakter yaratma geri geliyordu. Şimdi C'yi biz yakalıyoruz.
Mod kuruldu: launcher'da **start_probe**'u seç, **yeni oyun** aç. Karakter yaratma çıkmadan haritada, Praven yanında başlamalısın.
1. Haritada **C** → "C #1 blocked" yazar. **Hiçbir ekran açılmamalı.** Açıldı mı?
2. **C** tekrar → "C #2 blocked, opening the screen ourselves" yazar ve karakter ekranı açılır. **Normal karakter ekranı mı** (statlar, Steve adı), yoksa **karakter yaratma** mı (soru, yüz editörü, sonra "kervana katıl" menüsü)?
3. **C** üçüncü kez (motorun kendi yolu) → yaratma zinciri geri geliyor mu?

- **Sonuç:  #1 blocked diyo ilk c ye basmada evet, opening the screen ouselves de diyo ikinci c ye basmada ama karakter ekranı açılmıyo, 3. basmada engines own way de klasik oyun başındaymış gibi başlatıyo direkt akışı**

## C kancası karakter ekranını durdurabiliyor mu? (2026-12-06, denendi: evet, cevap 1 ekranı durduruyor)

İlk denemede C kancası çalıştı. Şimdi kanca motora bir cevap veriyor: **tek** basışta "1", **çift** basışta "0".
Hangisinde karakter ekranının açılmadığını görürsek, o ekranın yerine kendi ekranımızı koyabiliriz.
Mod zaten kuruldu (hook_probe). Launcher'da seç, yeni oyun aç, karakter yaratmayı geç.
1. Haritada **C**'ye bas → "UW probe: C #1, answered 1" yazar. **Karakter ekranı açıldı mı?** Açıldıysa kapat.
2. **C**'ye tekrar bas → "UW probe: C #2, answered 0" yazar. **Karakter ekranı açıldı mı?**
    - **Sonuç: answered1 yazınca yani haritada ilk c ye basışta açılmadı karakter ekranı answered 0 yazınca yani #2 basışında açıldı ama isim değiştirilebiliyo bunu anlamadım farklı bi olay buyuk ihtimal yani oyun ortasında isim değiştilebiliyomu nativede bilmiyom**

## Motorun gizli kancaları (2026-12-06, denendi: C ve ok atma çalıştı, yükseltme çalışmadı)

Oyunun günlüğü, motorun 6 betiği adıyla aradığını ama bulamadığını gösterdi. UW artık bunları yazabiliyor. Bu deneme modu
her birinde ekrana bir satır yazdırır; hangisinin gerçekten çağrıldığını görürüz. En önemlisi C tuşu: bu çalışırsa
karakter yaratma ekranını atlayan başlangıca bir kapı açılır.

Kurmak için proje klasöründe bir kez şunu çalıştır: `cargo run -q -p uw_cli --bin uw -- build examples/probes/hook_probe`, sonra
launcher'da **hook_probe** modunu seç, yeni oyun aç ve karakter yaratmayı geç.
1. Haritada **C** tuşuna bas → ekranın sol altında **"UW probe: character screen requested (C)"** yazıyor mu? Karakter ekranı yine açılıyor mu?
2. Parti ekranında (P) yükseltilebilir bir askerin **yükselt** düğmesine bas → **"UW probe: troop upgrade button clicked"** yazıyor mu?
3. Bir savaşta ok ya da cirit at → **"UW probe: missile launched"** yazıyor mu? Suya atınca **"missile dived into water"** de çıkıyor mu?

- **Sonuç: evet "C" olan çalıştı ama asker yukseltmede bişey yazmadı, missile lanched de yazdı çalıştı o da ok atınca denedim oldu**

## D — `wait` ilk deneme (2026-12-06, oyunda henüz denenmedi)

Küçük bir deneme modu: `fn sahne() { display_message("1"); wait 3 seconds; display_message("2"); wait 1 day; display_message("3") }` ve bir tuşla `start sahne()`.
1. Bir sahnede (köy, şehir sokağı) tuşa bas → hemen **"1"**, 3 saniye sonra **"2"** yazmalı. 3 saniye dolmadan tuşa tekrar basınca ikinci bir "1" çıkmamalı.
2. Haritaya çık, bir gün bekle (boşluk tuşu) → **"3"** yazmalı.
3. "2"den sonra haritada kaydet, oyunu kapat, kaydı aç, bir gün bekle → **"3"** yine yazmalı.
- **Sonuç:**

### Derleyici: CodeRabbit'in ertelenen bulguları (2026-12-06, C1.4 / C3.3 düzeltme turu; oyunda denenecek bir şey yok)

Düzeltilenler: `uw rename module` başka dosyanın üstüne yazmıyor, geçici kilit yalnız yeni dosya olarak açılıyor, eski kilitte elle yeniden adlandırma derlemeyi durduruyor, `Camp(a(), b())` metinleri birbirini ezmiyor. 2 inceleme turu doldu, kalanlar:
- `uw rename module` taşımasında, dosya bağlandıktan sonra bir editör aynı anda kaynağı kaydederse çok kısa bir an kalıyor (içerik karşılaştırılıyor ama silme ile arasında an var). Tam çözüm: işletim sisteminin "üstüne yazmadan taşı" çağrısı (Windows MoveFileEx bayraksız, Linux renameat2).
- Aynı anda iki `uw rename module` çalışırsa ikincisi birincinin kaydını düşürebilir: kilidi okumadan önce süreçler arası kilit gerekiyor.
- Eski kilitte `features/a_b.uw` → `features/a.uw` adlandırması kaçabilir: `uwlist_a_b_…` adı `a` dosyasına da uyuyor (dosya adında `_` belirsizliği).
- Kurucu: satır artık değerlerden önce alınıyor. Bir değer eski bir tutamaçla aynı satırın metnini okursa yeni metni görür (`Camp(label = "yeni", copy = eski.label)`); bir değer satır boşaltırsa (`max 1` doluyken) kurucu yine `none` verir. İkisi de seyrek; metinleri satır yerine geçici bir yerde tutmak çözer.


## 3. tur — Free Company (2026-12-02 düzeltmeleri) + A0 bellek deneyi

Free Company modunu (`examples/company`) derleyip Warband'a kurduktan sonra **yeni oyun** açıp aşağıdakileri dene:

1. **K ile açılan bölük ekranının kapanması (X / Close ve alt ekranlar)**
    - Önceki bildirimin: X'e ya da bir alt ekrana basınca yazılar gidiyor, boş parşömen ekranda kalıyordu; alt ekranlarda "Close" yerine "Return" olmalıydı; alt yazı HUD düğmesinin üstüne biniyordu.
    - Ne değişti: 3B görev sahnelerinde boş kalan kayıt arka planı kaldırıldı, tüm ekranlar kapanınca silinen parşömen katmanına geçti; alt ekranlara merkeze dönen **"Return"** düğmesi eklendi; merkez satır aralığı açıldı.
    - Beklenen: (a) Merkez ekranda alt yazı hiçbir düğmenin üstüne binmiyor; (b) **X** veya **Close** deyince parşömen dahil ekran tamamen kapanıyor; (c) alt ekranlarda (Defter, Sözleşmeler, Kamp vb.) **Return** deyince temizce merkez ekrana dönülüyor.
    - **Sonuç:  "k opens this book..." yazısı ile "show or hide banner.." yazsı çakışmıyor. ve return var artık ve close tam kapatıyor. çalışıyor**&#32;
2. **Savaşta V tuşuyla Savaş Narası (Battle Cry)**
    - Önceki bildirimin: Savaş narası menüden olmaz, savaşta bir tuşa bağlanmalı.
    - Ne değişti: Savaş alanında **V** tuşuna basınca Savaş Narası atılıyor; merkez ekrandaki düğme artık savaş kaydını ("Battle record") açıyor.
    - Beklenen: Savaşta **V**'ye basınca moral/nara bildirimi çıkıyor ve diğer oyun kısayollarıyla çakışmıyor.
    - **Sonuç: evet çalışıyor**
3. **Eğitim parkuru yeri ve sahne değişince iptali**
    - Önceki bildirimin: Eğitim parkuru şehir sokaklarında binaların içine giriyordu ve handa bile süre saymaya devam ediyordu.
    - Ne değişti: Eğitim parkuru artık geniş açık eğitim sahasına açılıyor; başka sahneye (han, sokak vb.) geçince aktif parkur ve sayaç otomatik iptal oluyor.
    - Beklenen: (a) Eğitim sahası açık alanda açılıyor, bayraklar binalara girmiyor; (b) parkur açıkken sahneden çıkınca veya hana girince üstte süre sayımı kalmıyor.
    - **Sonuç: sahne değişince iptal oluyo ama bayraklar hala pathfinding rotasıan göre değil direkt karakterin onunde yani yollara ayarlı değil bu mikro mu makro mu bilmiyorum**
4. **Handa zar oyunu açınca ocak çıkmaması**
    - Önceki bildirimin: Handa zar ekranını açınca önümüze dev gri bir ocak/fırın çıktı.
    - Ne değişti: Zar ekranını açarken sahneye ateş/ocak nesnesi doğurma kaldırıldı.
    - Beklenen: Handa zar oynarken sahnede fazladan nesne/ocak çıkmıyor.
    - **Sonuç: çalışıyor<br><br>benim notlarım: hala mod tam değil sergant ekibi ver diyorum svadyalı milis veriyo yani isimleri doğru ama techizatları filan svadyalı milis ile filan aynı bu bilinçli mi bilmiyorum, bu sadece bir ornek bu modu flagshipten kaldıralım yerine ekonomi-tüccarlık modu yapıcaz daha kapsamlı bu mod test modu olcak flagship değil.**<br>
5. **A0 bellek düzeltmesi (\*\*\*\*****`alex`** **modu, yeni oyun — değirmen ve yoldaş ilişkisi)**
    - Önceki bildirimin: 10.000 altınla bile köyde "Build a mill" çıkmıyordu (değirmen bilgisi köyün ticaret malı fiyat yuvasına yazıldığı için).
    - Ne değişti: UW'nin kendi listeleri ve nesne alanları artık Native'in tüm slot aralıklarının (asker ilişkisi 0..463, köy mal fiyatları 0..534) tamamen üstünde ayrılıyor.
    - Beklenen: Yeni `alex` oyununda bir köyde **"Build a mill"** seçeneği görünüyor ve kurulabiliyor; **J** sıralama listesi kullanılıp kaydedilip yüklenince yoldaş ilişkisi bozulmuyor.
    - **Sonuç: mill i denedim evetseçenek çıktı ve yaptım bişeyler yazdı ama haftalık butce raporuna yansımadı nedense mikro mu makro mu bilmiyorum hata**

## Hata kaydı denemesi — `log_probe` (2026-12-05, tek adım)

1. **Bilerek bozuk küçük mod: oyunun hata kaydını görmek**
    - Ne için: oyun bir betik hatası görünce bunu Warband klasöründeki `rgl_log.txt` dosyasına yazar. Yeni `uw log` komutu bu satırları
        `.uw` dosyasındaki satıra çeviriyor; ama oyunun bu satırları tam olarak nasıl yazdığını henüz kendi gözümüzle görmedik.
    - Ne yapacaksın: `uw build examples/log_probe` ile modu kur. Launcher'da **log\_probe** modunu seç, **yeni oyun** başlat, ilk ekran
        gelince oyunu kapat. Sonra Warband klasöründeki (Modules klasörünün yanındaki) `rgl_log.txt` dosyasını aç; içinde

        `SCRIPT ERROR` ya da `SCRIPT WARNING` geçen bütün satırları aşağıya yapıştır. Hiç yoksa "yok" yaz; oyun kapanırsa "oyun kapandı" yaz.
    - Beklenen: iki hata satırı (biri `uw_probe_out_of_list`, biri `uw_probe_missing_script` adını taşıyor). Oyunun kendisi bozulmaz.
    - **Sonuç:<br>direkt yazıyorum tum log dosyasını (praven tuccarının oldugu ilk goreve kadar ilerledim):**<br>Starting new log file.

     Version:  1.174&#32;

    &#32;

    -- OS: Microsoft  (build 9200), 64-bit

    -- RAM: Available physical RAM: 4095MB/4096MB

    -- CPU: Intel(R) Core(TM) i7-9750H CPU @ 2.60GHz (GenuineIntel)

     - L2 cache size: 256K

     - CPU Features: FPU MMX SSE SSE2 SSE3 SSSE3 EST HTT&#32;

     - Number of CPUs: 12 ( Speed: \~2592MHz / \~2592MHz / \~2592MHz / \~2592MHz / \~2592MHz / \~2592MHz / \~2592MHz / \~2592MHz / \~2592MHz / \~2592MHz / \~2592MHz / \~2592MHz )

    &nbsp;

    -- GPU:

     - D3D9 Adapter: 0 / Driver: nvldumd.dll / Description: NVIDIA GeForce GTX 1660 Ti

     - Texture Memory: 4095 ( Available Texture Memory: 4040 )

    &nbsp;

     Received stats and achievements from Steam

    &#32;

     Processing Ini File {

     Module\_name =  Calradia&#32;

     Num Hints =  12&#32;

     Setting Map Min X =  -180.000000&#32;

     Setting Map Max X =  180.000000&#32;

     Setting Map Min Y =  -145.000000&#32;

     Setting Map Max Y =  145.000000&#32;

     Setting Time Multiplier =  0.250000&#32;

     Setting Seeing Range Multiplier =  6.500000&#32;

     Setting Track Spotting Multiplier =  0.800000&#32;

     Setting player\_wounded\_treshold =  5.000000&#32;

     Setting hero\_wounded\_treshold =  15.000000&#32;

     Setting Skill Prisoner Management Bonus =  5&#32;

     Setting Skill Leadership Bonus =  3&#32;

     Setting Base Companion Limit =  20&#32;

     Setting player\_xp\_multiplier =  2.000000&#32;

     Setting hero\_xp\_multiplier =  2.000000&#32;

     Setting regulars\_xp\_multiplier =  3.000000&#32;

     Setting damage\_interrupt\_attack\_treshold =  3.000000&#32;

     Setting damage\_interrupt\_attack\_treshold\_mp =  1.000000&#32;

     Setting armor\_soak\_factor\_against\_cut =  0.800000&#32;

     Setting armor\_soak\_factor\_against\_pierce =  0.650000&#32;

     Setting armor\_soak\_factor\_against\_blunt =  0.500000&#32;

     Setting armor\_reduction\_factor\_against\_cut =  1.000000&#32;

     Setting armor\_reduction\_factor\_against\_pierce =  0.500000&#32;

     Setting armor\_reduction\_factor\_against\_blunt =  0.750000&#32;

     Setting horse\_charge\_damage\_multiplier =  1.000000&#32;

     Setting couched\_lance\_damage\_multiplier =  0.650000&#32;

     Setting fall\_damage\_multiplier =  1.000000&#32;

     Setting shield\_penetration\_offset =  30.000000&#32;

     Setting shield\_penetration\_factor =  3.000000&#32;

     Setting missile\_damage\_speed\_power =  1.900000&#32;

     Setting melee\_damage\_speed\_power =  2.000000&#32;

     Setting multiplayer\_walk\_enabled =  0&#32;

     Setting mission\_object\_prune\_time =  180&#32;

     Scan Module Textures =  1&#32;

     Scan Module Sounds =  0&#32;

     Loading Resource  test&#32;

     Loading Resource  textures\_face\_gen&#32;

     Loading Resource  shaders&#32;

     Loading Resource  textures&#32;

     Loading Resource  ccoop\_extra\_ui\_textures&#32;

     Loading Resource  materials&#32;

     Loading Resource  materials\_face\_gen&#32;

     Loading Resource  ccoop\_extra\_ui\_materials&#32;

     Loading Resource  uimeshes&#32;

     Loading Resource  meshes\_face\_gen&#32;

     Loading Resource  helpers&#32;

     Loading Resource  map\_tree\_meshes&#32;

     Loading Resource  map\_icon\_meshes&#32;

     Loading Resource  particle\_meshes&#32;

     Loading Resource  skeletons&#32;

     Loading Resource  tree\_meshes&#32;

     Loading Resource  xtree\_meshes&#32;

     Loading Resource  grass\_meshes&#32;

     Loading Resource  plant\_meshes&#32;

     Loading Resource  body\_meshes&#32;

     Loading Resource  object\_meshes&#32;

     Loading Resource  object\_bodies&#32;

     Loading Resource  goods\_meshes&#32;

     Loading Resource  item\_meshes1&#32;

     Loading Resource  horse\_a&#32;

     Loading Resource  arabian\_horses&#32;

     Loading Resource  arabian\_castle&#32;

     Loading Resource  food&#32;

     Loading Resource  beards&#32;

     Loading Resource  armors\_b&#32;

     Loading Resource  armors\_c&#32;

     Loading Resource  armors\_d&#32;

     Loading Resource  armors\_e&#32;

     Loading Resource  armors\_f&#32;

     Loading Resource  armors\_g&#32;

     Loading Resource  armors\_h&#32;

     Loading Resource  armors\_i&#32;

     Loading Resource  boots\_b&#32;

     Loading Resource  boots\_c&#32;

     Loading Resource  helmets&#32;

     Loading Resource  helmets\_b&#32;

     Loading Resource  village\_houses&#32;

     Loading Resource  village\_houses\_a&#32;

     Loading Resource  village\_houses\_b&#32;

     Loading Resource  hair&#32;

     Loading Resource  deneme&#32;

     Loading Resource  interiors\_a&#32;

     Loading Resource  interiors\_b&#32;

     Loading Resource  interiors\_c&#32;

     Loading Resource  arena&#32;

     Loading Resource  map\_icons\_b&#32;

     Loading Resource  castle\_a&#32;

     Loading Resource  dungeon&#32;

     Loading Resource  stone\_houses&#32;

     Loading Resource  snowy\_houses&#32;

     Loading Resource  snowy\_castle&#32;

     Loading Resource  helmets\_d&#32;

     Loading Resource  helmets\_e&#32;

     Loading Resource  helmets\_f&#32;

     Loading Resource  castle\_b&#32;

     Loading Resource  square\_keep&#32;

     Loading Resource  anim\_b&#32;

     Loading Resource  shields&#32;

     Loading Resource  shields\_b&#32;

     Loading Resource  weapon\_meshes\_c&#32;

     Loading Resource  xtree\_meshes\_b&#32;

     Loading Resource  map\_icons\_c&#32;

     Loading Resource  pictures&#32;

     Loading Resource  user\_interface\_b&#32;

     Loading Resource  user\_interface\_c&#32;

     Loading Resource  scene\_encounter\_spot&#32;

     Loading Resource  interior\_thirsty\_lion&#32;

     Loading Resource  scene\_small\_tavern&#32;

     Loading Resource  weapon\_meshes1&#32;

     Loading Resource  weapon\_meshes\_b&#32;

     Loading Resource  houses1&#32;

     Loading Resource  wall\_meshes1&#32;

     Loading Resource  town\_houses&#32;

     Loading Resource  doors&#32;

     Loading Resource  churches&#32;

     Loading Resource  town\_houses\_b&#32;

     Loading Resource  castle\_c&#32;

     Loading Resource  castle\_d&#32;

     Loading Resource  castle\_e&#32;

     Loading Resource  castle\_f&#32;

     Loading Resource  castle\_g&#32;

     Loading Resource  castle\_h&#32;

     Loading Resource  castle\_i&#32;

     Loading Resource  gatehouse&#32;

     Loading Resource  viking\_houses&#32;

     Loading Resource  fake\_houses&#32;

     Loading Resource  town\_houses\_c&#32;

     Loading Resource  banners&#32;

     Loading Resource  map\_flags&#32;

     Loading Resource  map\_flags\_b&#32;

     Loading Resource  map\_flags\_c&#32;

     Loading Resource  map\_flags\_d&#32;

     Loading Resource  particles\_2&#32;

     Loading Resource  prisons&#32;

     Loading Resource  prisons\_b&#32;

     Loading Resource  interiors\_d&#32;

     Loading Resource  costumes\_b&#32;

     Loading Resource  costumes\_c&#32;

     Loading Resource  arena\_costumes&#32;

     Loading Resource  boots\_a&#32;

     Loading Resource  terrain\_borders&#32;

     Loading Resource  terrain\_borders\_b&#32;

     Loading Resource  terrain\_borders\_c&#32;

     Loading Resource  skyboxes&#32;

     Loading Resource  object\_b&#32;

     Loading Resource  tree\_e\_meshes&#32;

     Loading Resource  destroy&#32;

     Loading Resource  destroy\_snowy&#32;

     Loading Resource  xtree\_meshes\_c&#32;

     Loading Resource  grass\_meshes\_b&#32;

     Loading Resource  interiors\_steppe&#32;

     Loading Resource  grooming\_horse&#32;

     Loading Resource  town\_houses\_d&#32;

     Loading Resource  horses\_b&#32;

     Loading Resource  ani\_horse\_mounted&#32;

     Loading Resource  deneme2&#32;

     Loading Resource  horse\_skeleton&#32;

     Loading Resource  steppe\_fake\_houses&#32;

     Loading Resource  weapon\_meshes\_d&#32;

     Loading Resource  tableau\_shields&#32;

     Loading Resource  heraldic\_armors&#32;

     Loading Resource  spear&#32;

     Loading Resource  weapons\_e&#32;

     Loading Resource  weapons\_f&#32;

     Loading Resource  instruments&#32;

     Loading Resource  sarranid\_armors&#32;

     Loading Resource  custom\_banner&#32;

     Loading Resource  simple\_primitives&#32;

     Loading Resource  ani\_man\_walk&#32;

     Loading Resource  ani\_twohanded&#32;

     Loading Resource  ani\_onehanded&#32;

     Loading Resource  ani\_death&#32;

     Loading Resource  ani\_stand\_guardsman&#32;

     Loading Resource  ani\_human\_mounted&#32;

     Loading Resource  ani\_lady\_stand&#32;

     Loading Resource  ani\_poses&#32;

     Loading Resource  ani\_stand\_shopkeeper&#32;

     Loading Resource  ani\_man\_cheer&#32;

     Loading Resource  ani\_stand\_onhorse&#32;

     Loading Resource  ani\_throw\_stone&#32;

     Loading Resource  ani\_strikes&#32;

     Loading Resource  ani\_equip\_arms&#32;

     Loading Resource  ani\_run\_p&#32;

     Loading Resource  ani\_run\_forward\_left\_right&#32;

     Loading Resource  uni\_strikes3&#32;

     Loading Resource  ani\_walk\_sideways&#32;

     Loading Resource  ani\_run\_sideways&#32;

     Loading Resource  ani\_stand&#32;

     Loading Resource  ani\_crouch\_down&#32;

     Loading Resource  ani\_low\_walk&#32;

     Loading Resource  ani\_turn\_man&#32;

     Loading Resource  ani\_attacks\_single&#32;

     Loading Resource  ani\_lancer&#32;

     Loading Resource  ani\_attacks&#32;

     Loading Resource  ani\_kicks&#32;

     Loading Resource  ani\_parry\_attack&#32;

     Loading Resource  ani\_walk\_backward&#32;

     Loading Resource  ani\_run\_lookingsides&#32;

     Loading Resource  ani\_defends&#32;

     Loading Resource  ani\_walk\_lookingsides&#32;

     Loading Resource  ani\_jump&#32;

     Loading Resource  ani\_wedding&#32;

     Loading Resource  arabian\_props&#32;

     Loading Resource  uni\_jump&#32;

     Loading Resource  uni\_stances&#32;

     Loading Resource  uni\_equip&#32;

     Loading Resource  uni\_strike&#32;

     Loading Resource  uni\_throws&#32;

     Loading Resource  uni\_fistswing&#32;

     Loading Resource  uni\_lord\_stand&#32;

     Loading Resource  uni\_defence&#32;

     Loading Resource  uni\_sideways&#32;

     Loading Resource  dart&#32;

     Loading Resource  armors\_new\_a&#32;

     Loading Resource  armors\_new\_b&#32;

     Loading Resource  armors\_new\_heraldic&#32;

     Loading Resource  armors\_new\_arena&#32;

     Loading Resource  crossbows&#32;

     Loading Resource  arabian\_armors&#32;

     Loading Resource  rock&#32;

     Loading Resource  costumes\_d&#32;

     Loading Resource  nordic\_helmets&#32;

     Loading Resource  sarranid\_helmets&#32;

     Loading Resource  sarranid\_armor&#32;

     Loading Resource  raw\_materials&#32;

     Loading Resource  khergit\_lady\_dress&#32;

     Loading Resource  vaegir\_helmets&#32;

     Loading Resource  gauntlets\_new&#32;

     Loading Resource  sarranid\_lady\_dress&#32;

     Loading Resource  sarranid\_boots&#32;

     Loading Resource  bride\_dress&#32;

     Loading Resource  full\_plate\_armor&#32;

     Loading Resource  weapon\_meshes\_e&#32;

     Loading Resource  fur\_armors\_a&#32;

     Loading Resource  ui\_server\_filter&#32;

     Loading Resource  warhorse\_new&#32;

     Loading Resource  ship&#32;

     Loading Resource  arabian\_houses&#32;

     Loading Resource  object\_c&#32;

     Loading Resource  tree\_f&#32;

     Loading Resource  interiors\_arabian&#32;

     Loading Resource  arabian\_village&#32;

     Loading Resource  valleyProps&#32;

     Loading Resource  workshops&#32;

     Loading Resource  barrier\_primitives&#32;

     Loading Resource  town\_houses\_e&#32;

     Loading Resource  wb\_mp\_objects\_a&#32;

     Loading Resource  prisonCart&#32;

     Loading Resource  ccoop\_extra\_ui\_meshes&#32;

    &#32;

    } //Processing Ini File Finished

     Loading Music...

     Loading Textures...

     Finished Loading Textures...

     L8 Format is  supported

     WARNING: UNABLE TO MAP SOUND CODE:  snd\_release\_crossbow\_medium&#32;

     WARNING: UNABLE TO MAP SOUND CODE:  snd\_release\_crossbow\_far&#32;

     WARNING: UNABLE TO MAP SOUND CODE:  snd\_bullet\_hit\_body&#32;

     WARNING: UNABLE TO MAP SOUND CODE:  snd\_player\_hit\_by\_bullet&#32;

     WARNING: UNABLE TO MAP GAME PRESENTATION CODE:  prsnt\_game\_start&#32;

     WARNING: UNABLE TO MAP GAME PRESENTATION CODE:  prsnt\_game\_escape&#32;

     WARNING: UNABLE TO MAP GAME SCRIPT CODE:  game\_check\_party\_sees\_party&#32;

     WARNING: UNABLE TO MAP GAME SCRIPT CODE:  game\_get\_party\_speed\_multiplier&#32;

     WARNING: UNABLE TO MAP GAME SCRIPT CODE:  game\_missile\_launch&#32;

     WARNING: UNABLE TO MAP GAME SCRIPT CODE:  game\_missile\_dives\_into\_water&#32;

     WARNING: UNABLE TO MAP GAME SCRIPT CODE:  game\_troop\_upgrades\_button\_clicked&#32;

     WARNING: UNABLE TO MAP GAME SCRIPT CODE:  game\_character\_screen\_requested&#32;

     Loading Module...

     Loading item kinds...

     Loading dialogs...

     Loading mission templates...

     Loading party templates...

    &#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: equip\_musket&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: equip\_musket&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: crouch\_stand\_man&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: crouch\_stand\_man&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: crouch\_greatsword\_cstance&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: crouch\_staff\_cstance&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: crouch\_fire\_pistol&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: crouch\_fire\_pistol&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: man\_reload&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: man\_reload&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: man\_reload&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: crouch\_staff\_cstance\_attack&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: crouch\_staff\_cstance\_attack&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: spear\_thrust\_overhead&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: spear\_thrust\_overhead&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: spear\_thrust\_overhead&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: spear\_thrust\_overhead&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: spear\_thrust\_overhead&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: reload\_pistol\_new&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: musket\_upper\_swing&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: musket\_upper\_swing&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: musket\_upper\_swing&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: musket\_upper\_swing&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: musket\_upper\_swing&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: musket\_thrust\_forward&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: musket\_thrust\_forward&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: musket\_thrust\_forward&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: musket\_thrust\_forward\_parry&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: musket\_thrust\_forward\_parry&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: equip\_pistol&#32;

    rgl\_post\_warning\_line: get\_skeleton\_anim failed for: equip\_pistol loading time:  14854&#32;

     Finished All...

     load\_map\_data complete.

     Init\_map complete.

     init\_meta\_mission complete.

     map mesh built.

     get\_ideal\_sun\_color.

     get\_ideal\_fog\_color.

     240 parties added.

     launch complete.

     Switching to menu window...

    &#32;

    Saving options...  OK!

    &#32;

    Frame# : 4031 Exiting network manager...  OK!

     Deleting resources...  OK!

     Exiting physics manager...  OK!

    &#32;

     num rt\_material : \<c: r  0 > / \<c: y 0 >

    &#32;

     Render Target Format Usages:

    &#32;

    Dumping resource usage information:&#32;

     #Full textures:  73&#32;

     #RT textures:  0&#32;

     #RT materials:  0&#32;

     #RT Memory usage:  0&#32;

     Exiting graphics manager...  OK!

    &#32;

    Current Config {&#32;

     first\_time : 0&#32;

     texture\_detail : 59&#32;

     render\_buffer\_size : 15&#32;

     max\_framerate : 144&#32;

     start\_windowed : 0&#32;

     use\_pixel\_shaders : 1&#32;

     use\_vertex\_shaders : 1&#32;

     fake\_reflections : 1&#32;

     show\_framerate : 0&#32;

     use\_ondemand\_textures\_ : 1&#32;

     use\_ondemand\_textures\_mt : 1&#32;

     disable\_music : 0&#32;

     disable\_sound : 0&#32;

     disable\_frequency\_variation : 0&#32;

     cheat\_mode : 1&#32;

     enable\_blood : 1&#32;

     enable\_edit\_mode : 0&#32;

     force\_single\_threading : 0&#32;

     debug\_mode : 0&#32;

     display\_width : 0&#32;

     display\_height : 0&#32;

     display\_bits : 32&#32;

     antialiasing : 0&#32;

     sample\_quality : 0&#32;

     alpha2coverage : 0&#32;

     force\_vsync : 1&#32;

     shadowmap\_quality : 0&#32;

     shader\_quality : 2&#32;

     postfx\_dof : 0&#32;

     postfx\_hdr : 0&#32;

     postfx\_autoexp : 0&#32;

     flora\_degrade\_distance : 100.000000&#32;

     flora\_lod\_detail : 0&#32;

     use\_instancing : 0&#32;

     use\_secure\_connection : 0&#32;

     max\_number\_of\_connections : 16&#32;

     look\_for\_server\_on\_this\_machine : 0&#32;

     music\_volume : 0.400000&#32;

     sound\_volume : 1.000000&#32;

     mouse\_sensitivity : 0.288100&#32;

     invert\_mouse : 0&#32;

     enable\_lighting : 1&#32;

     enable\_particles : 1&#32;

     enable\_blood : 1&#32;

     enable\_character\_shadows : 1&#32;

     enable\_accurate\_shadows : 1&#32;

     number\_of\_corpses : 3&#32;

     grass\_density : 50&#32;

     combat\_speed : 2&#32;

     friend\_combat\_difficulty : 0&#32;

     adapter\_format : 0&#32;

     reduce\_combat\_ai : 2&#32;

     reduce\_campaign\_ai : 2&#32;

     combat\_difficulty : 0&#32;

     display\_labels : 1&#32;

     display\_targeting\_reticule : 1&#32;

     display\_attack\_direction : 0&#32;

     turn\_camera\_with\_horse\_in\_first\_person : 2&#32;

     verbose\_damage : 1&#32;

     verbose\_shot\_difficulty : 1&#32;

     battle\_size : 0.342200&#32;

     attack\_direction\_control : 2&#32;

     defend\_direction\_control : 0&#32;

     lance\_control : 0&#32;

     anisotropic\_filtering : 1&#32;

     enable\_environment\_shadows : 1&#32;

     verbose\_casualties : 1&#32;

     verbose\_experience : 1&#32;

     realistic\_shadows\_on\_plants : 2&#32;

     number\_of\_ragdolls : 3&#32;

     gamma : 2.200000&#32;

     character\_detail : 0.500000&#32;

     character\_shadow\_detail : 0.500000&#32;

     control\_mouse\_movement\_y\_scale : 1.500000&#32;

     blood\_stains : 1&#32;

     use\_winmm\_audio : 0&#32;

     auto\_gfx\_quality : 0&#32;

     enable\_gamepad\_vibration : 1&#32;

    }

    &#32;

    Closing log file...  <br>

2. **`--debug`****: bir seçeneğin neden çıkıp çıkmadığını oyunda görmek**
    - Ne için: `uw build --debug`, seçeneklerin koşullarını parça parça oyun ekranına yazıyor; oyunda hiç denenmedi.
    - Ne yapacaksın: `uw build examples/alex --debug` ile kur, Alex modunda bir köye gir ve köy menüsünü aç.
        Ekranın sol altında `[uw features/mill.uw:19] option build_mill: …` diye başlayan satırları aşağıya yaz.
    - Beklenen: koşulun her parçası için bir satır, sonunda `yes` ya da `NO` (yanında altın miktarın). 300 altının altındaysan
        `NO` görmelisin ve "Build a mill here" seçeneği çıkmamalı. Bitince `--debug` olmadan yeniden kur.
    - **Sonuç: log şeyleri çıktı display\_messae ile yazılanlar yes no filan da yazdı displaymessage ile log çalışıyo sanırım**

## Henüz düzelmeyenler (tekrar deneme gerekmez)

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

### Free Company: 2. turun bulguları (30 Kasım gece; #1–#7 2026-12-02'de düzeltildi, 3. turda denenecek)

Çalışanlar: Praven'deki masa çıktı; sol üstteki bölük yazısı ve çubuklar artık temiz; merkez ekran ve sayfalar parşömen.

1. **~~X'e basınca ekran kapanmıyor~~** → **Düzeldi (2026-12-02, 3. tur #1):** Kök neden kitte kanıtlandı (`module_presentations.py:7621`): 3B görev sahnelerinde kayıt alanı `background_mesh = mesh_load_window` kapanınca ekranda kalıyor; tüm 9 ekranda `ui.mesh(mesh.load_window)` katmanına geçildi.
2. **~~Alt ekranlarda "Close" yerine "Return"~~** → **Düzeldi (2026-12-02, 3. tur #1):** 8 alt ekrana merkeze (`hub.open()`) dönen "Return" düğmesi eklendi.
3. **~~Merkez ekranın alt yazısı çakışması~~** → **Düzeldi (2026-12-02, 3. tur #1):** Satır aralığı sıkılaştırılıp alt yazı `y = 0.055`'e alındı.
4. **~~Savaş narası menüden olmaz~~** → **Düzeldi (2026-12-02, 3. tur #2):** Savaşta canlı `V` tuşu bağlandı; merkez düğme savaş kaydına çevrildi.
5. **~~Eğitim parkuru şehirde saçma~~** → **Düzeldi (2026-12-02, 3. tur #3):** Parkur açık `training_ground_horse_track_1` sahnesine taşındı, şehir/han sahneleri engellendi.
6. **~~Handa önümüze ocak çıktı~~** → **Düzeldi (2026-12-02, 3. tur #4):** Zar açılışında iç mekâna ocak/ateş doğurma kaldırıldı.
7. **~~Eğitim süresi handa da sayıyor~~** → **Düzeldi (2026-12-02, 3. tur #3):** `on mission.before_mission_start` ile sahne değişiminde aktif parkur/zamanlayıcı iptal ediliyor.
8. **Kafa (portre) boyutları küçük** ve ayarlanamıyor (günlükteki kaptan). Eski A8.4 ile aynı sorun. \[makro adayı\]
9. Genel not (sahibi): "daha çok yolu var"; amiral gemisi seviyesi için her ekran ve akış tek tek elden geçecek.
10. **Sahibinin kararı (2026-12-05):** Free Company artık **test modu**, amiral gemisi değil. Amiral gemisi daha kapsamlı
    **ekonomi/tüccarlık modu** olacak (kapsamı sonra konuşulacak).

### 3. tur sonucu (2026-12-05): #1–#7 ve değirmen seçeneği çalışıyor. Ertelenen mikro hatalar

Sahibinin sözü: "şimdi mikro hatalara bakma, derleyici ve dil daha önemli". Üçü de ilk bakışta sınav kodunun hatası \[mikro\];

derleyici işi bir durağa gelince bakılacak.

1. Eğitim bayrakları yola göre dizilmiyor, karakterin hemen önüne çıkıyor. \[mikro\]
2. `alex`: değirmen kuruluyor ama haftalık bütçe raporunda görünmüyor. \[mikro adayı; Native raporuna satır ekleme yolu bakılacak\]
3. Free Company: "çavuş ekibi" isimleri doğru ama teçhizatı Svadyalı milisle aynı. \[mikro\]

Hepsi yol haritasında; düzelince burada "tekrar dene" diye yeniden çıkacaklar.

1. Oyun Praven'de başlamıyor; stat/ad ekranı ve yüz editörü yine çıkıyor. Girdiğin ad ve yüz sonra koddakiyle eziliyor.
       **Neden henüz yok:** üç denemede bu iki ekran oyun motorunun kendi adımı çıktı; bir deney daha (A2) gerekiyor.
2. Karakter ekranında (C) ad yine değiştirilebiliyor. **Neden:** 1 ile aynı kök; birlikte çözülecek.
3. **Düzeldi (5. tur):** haritada partiye istediğin simgeyi koymak ve ekran renkleri artık çalışıyor. Konuşma kutusundaki
       yüz hâlâ biraz küçük (sınav kodunun ayarı; sonraki turda büyütülecek).
4. Hesap makinesinin düğmeleri ara sıra takılıyor. **Neden:** henüz bilinmiyor; renkler artık düzeldiği için sonraki turda tek bir denemeyle bakılacak.
5. **Değirmen yok (10.000 altınla da).** **Neden: derleyici hatası, A0'da düzelecek** — değirmen bilgisi köyde oyunun mal
       fiyatlarını tuttuğu yere yazılıyor; orası hiç boş olmadığı için oyun "değirmen zaten var" sanıyor. Para ile ilgisi yok.
6. **Ekran açıkken Esc oyunun duraklatma menüsünü de açıyor.** **Neden:** derleyici hatası değil; oyun motoru Esc'yi bu
       yöntemle yakalasak da kendi menüsünü açıyor. Başka modların çözümüne bakılacak; yoksa "oyunun sınırı" diye yazılacak.
7. **Yoldaşlarla gezilebilen kamp** (senin asıl kamp isteğin). **Neden:** yeni bir sınav; önce tasarlanacak, sonra yazılacak.
8. Kamp menüsünden yeniden dinlenince parti tıkladığın yere birkaç adım yürüyor; ayrıca dinlenme 8 saat dolmadan (yaklaşık
       1 saatte) menüye dönüyor. **Neden:** henüz bilinmiyor; oyunun kendi benzer seçeneği de aynı yöntemi kullanıyor, onunla

       karşılaştırılacak.
9. Ağaç yalnız belli açılardan vuruluyor ve devrilince altı açık görünüyor. **Neden:** seçtiğimiz ağaç modelinin kendisi;
       başka model ya da devrilince oyunun kendi devrik ağacına geçmek denenecek.
10. **Senin iki dil sorun** (4. tur): **"Özellik yalnız belli yerlerde çalışabiliyor mu?"** — Dilin planında var ("şu
    görev sahnesindeyken çalış" diye yazmak), ama derleyiciye henüz girmedi; yol haritasında C durağı. Bugün yalnız kodun

    içinde "hangi sahnedeyim" diye bakılabiliyor (gizlilik yazısı bu turda "düşman yoksa gösterme" ile çözüldü).

    **"Kendi görev sahnemi (ör. zindandan kaçış) kurup kullanabilir miyim?"** — Dilin planında var (yeni görev türü ve yeni

    sahne tanımlamak), derleyiciye henüz girmedi. Girdiğinde ilk sınavı tam senin örneğin olacak: gardiyanlardan

    saklanarak zindandan kaçış.

---

\<sub>Ajanlar için: 1.–4. turların sahibince doldurulmuş sayfaları sözcüğü sözcüğüne `docs/arsiv/checkup-2026-11.md` sonunda;

deney gerçekleri `docs/KNOWLEDGE.md` \[DENEY 2026-11-29b/c/d/e\]. Bu tur (5. tur) → ROADMAP A8 liste: 1 → 20; 2 → 21; 3 → 23;

4 → 22; 5–6 → K-RENK (derleyici oturumu); 7 → 24 + K-SİMGE. "Derleyici düzeltmesi kuruldu" notunu derleyici oturumu ekler;

not yoksa 5–7 atlanır. Henüz düzelmeyenler: 1–2 → A2/A8.7; 3 → K-RENK/K-SİMGE; 4 → A8.6; 5 → K3 (A0); 6 → A8 "Esc = motor

davranışı"; 7–8 → A8 "Sınav istekleri" ve "Kamp dinlenmesi 8 saat"; 9 → A8 ağaç; 10 → A8 "Sahibinin dil soruları" (C, §12.1).

4. turda geçenler (tekrar sorulmuyor): HUD "Chapter I" görünüyor ve kayboluyor, gizlilik yazısı savaşta, vuruş hasarı,

ağaç devrilme, satır bölme, kamp sayacı. Biçim: numaralı başlık (ne ve hangi tuş) · "Önceki bildirimin" alıntısı · "Ne

değişti" · "Beklenen:" alt maddeler · boş "**Sonuç:**" satırları. \*\*Yalnız tuş ve ekranda görüneni yaz; ajan terimi kullanma;

deneme mümkünse tek adım.\*\* Yeni hata biçimi: belirti · nasıl tekrarlanır · tahmin · önem.<br>

**Sınıflama (KARARNAMELER "Oyun bulgusu önce sınıflanır"; kanıt ROADMAP A2–A5, A8):** 1.–3. tur önceki sayfada (arşiv).

4. tur: sinematikte HUD/koşma \[mikro\] · gizlilik sırası ve şehirde gösterme \[mikro\] · "özellik belli yerde" \[makro: C, planlı\] ·

"kendi görev sahnem" \[makro: §12.1 `new mission_template`/`new scene`, planlı\] · eksi can \[mikro\] · portre küçük \[mikro\] ·

dinlenme erken dönüyor \[belirsiz\].\</sub>
