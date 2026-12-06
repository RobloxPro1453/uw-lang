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
5. **A0 bellek düzeltmesi (****`alex`** **modu, yeni oyun — değirmen ve yoldaş ilişkisi)**
    - Önceki bildirimin: 10.000 altınla bile köyde "Build a mill" çıkmıyordu (değirmen bilgisi köyün ticaret malı fiyat yuvasına yazıldığı için).
    - Ne değişti: UW'nin kendi listeleri ve nesne alanları artık Native'in tüm slot aralıklarının (asker ilişkisi 0..463, köy mal fiyatları 0..534) tamamen üstünde ayrılıyor.
    - Beklenen: Yeni `alex` oyununda bir köyde **"Build a mill"** seçeneği görünüyor ve kurulabiliyor; **J** sıralama listesi kullanılıp kaydedilip yüklenince yoldaş ilişkisi bozulmuyor.
    - **Sonuç: mill i denedim evetseçenek çıktı ve yaptım bişeyler yazdı ama haftalık butce raporuna yansımadı nedense mikro mu makro mu bilmiyorum hata**

## Hata kaydı denemesi — `log_probe` (2026-12-05, tek adım)

1. **Bilerek bozuk küçük mod: oyunun hata kaydını görmek**
    - Ne için: oyun bir betik hatası görünce bunu Warband klasöründeki `rgl_log.txt` dosyasına yazar. Yeni `uw log` komutu bu satırları
      `.uw` dosyasındaki satıra çeviriyor; ama oyunun bu satırları tam olarak nasıl yazdığını henüz kendi gözümüzle görmedik.
    - Ne yapacaksın: `uw build examples/log_probe` ile modu kur. Launcher'da **log_probe** modunu seç, **yeni oyun** başlat, ilk ekran
      gelince oyunu kapat. Sonra Warband klasöründeki (Modules klasörünün yanındaki) `rgl_log.txt` dosyasını aç; içinde
      `SCRIPT ERROR` ya da `SCRIPT WARNING` geçen bütün satırları aşağıya yapıştır. Hiç yoksa "yok" yaz; oyun kapanırsa "oyun kapandı" yaz.
    - Beklenen: iki hata satırı (biri `uw_probe_out_of_list`, biri `uw_probe_missing_script` adını taşıyor). Oyunun kendisi bozulmaz.
    - **Sonuç:**

2. **`--debug`: bir seçeneğin neden çıkıp çıkmadığını oyunda görmek**
    - Ne için: `uw build --debug`, seçeneklerin koşullarını parça parça oyun ekranına yazıyor; oyunda hiç denenmedi.
    - Ne yapacaksın: `uw build examples/alex --debug` ile kur, Alex modunda bir köye gir ve köy menüsünü aç.
      Ekranın sol altında `[uw features/mill.uw:19] option build_mill: …` diye başlayan satırları aşağıya yaz.
    - Beklenen: koşulun her parçası için bir satır, sonunda `yes` ya da `NO` (yanında altın miktarın). 300 altının altındaysan
      `NO` görmelisin ve "Build a mill here" seçeneği çıkmamalı. Bitince `--debug` olmadan yeniden kur.
    - **Sonuç:**

## Henüz düzelmeyenler (tekrar deneme gerekmez)

### Derleyici: `call.script(<sayı>)` kiti çökertiyor (2026-12-05, A1.4 sırasında bulundu; oyunda denenecek bir şey yok)

- `call.script(99999)` gibi çıplak sayıyla betik çağrısını UW kabul ediyor, ama kit `(call_script, 99999)` satırında çöküyor
  (`process_operations.py:446`, sayının `startswith`'i yok). Değişkenle (`let id = 99999` · `call.script(id)`) derleniyor.
  Düzeltme: denetim bunu yakalamalı ya da sayı bir yerel değişkene konup verilmeli (makro, derleyici işi).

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

### Derleyici: CodeRabbit'in ertelenen bulguları (2026-12-06, C1.4 / C3.3 düzeltme turu; oyunda denenecek bir şey yok)

Düzeltilenler: `uw rename module` başka dosyanın üstüne yazmıyor, geçici kilit yalnız yeni dosya olarak açılıyor, eski kilitte elle yeniden adlandırma derlemeyi durduruyor, `Camp(a(), b())` metinleri birbirini ezmiyor. 2 inceleme turu doldu, kalanlar:
- `uw rename module` taşımasında, dosya bağlandıktan sonra bir editör aynı anda kaynağı kaydederse çok kısa bir an kalıyor (içerik karşılaştırılıyor ama silme ile arasında an var). Tam çözüm: işletim sisteminin "üstüne yazmadan taşı" çağrısı (Windows MoveFileEx bayraksız, Linux renameat2).
- Aynı anda iki `uw rename module` çalışırsa ikincisi birincinin kaydını düşürebilir: kilidi okumadan önce süreçler arası kilit gerekiyor.
- Eski kilitte `features/a_b.uw` → `features/a.uw` adlandırması kaçabilir: `uwlist_a_b_…` adı `a` dosyasına da uyuyor (dosya adında `_` belirsizliği).
- Kurucu: satır artık değerlerden önce alınıyor. Bir değer eski bir tutamaçla aynı satırın metnini okursa yeni metni görür (`Camp(label = "yeni", copy = eski.label)`); bir değer satır boşaltırsa (`max 1` doluyken) kurucu yine `none` verir. İkisi de seyrek; metinleri satır yerine geçici bir yerde tutmak çözer.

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
