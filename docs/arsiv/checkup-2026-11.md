# ARŞİV — CHECKUP.md eski içeriği (2026-11)
> Durum: arşiv. Güncel: docs/CHECKUP.md
> Taşındı: 2026-11-29 belge yenilemesi

Aşağıda eski CHECKUP.md'nin tamamı, değiştirilmeden durur (canlı dosya yenilendi; sınav ve hata sahipliği ROADMAP A0/A'dadır). Python 2.7 notu DEVELOPMENT'a taşınmak üzere raporlandı.

# Kontrol listesi

Düzeltilmeden bildirilen hatalar ve sahibinin elle denemesi gerekenler. Düzeltilen madde silinir (kaydı CHANGELOG'da kalır).

## Elle bakılacak

Otomatik testin göremediği, sahibinin bir kez gözle bakması gereken şeyler. Her madde: nereye tıklanır, ne görülmeli.

**Oyun deneyi kuyruğu.** Döngü soru sormaz; oyunu açmayı gerektiren deneyleri buraya **tek tek**, adım adım yazar ve beklemeden başka işe geçer. Sahibi sırayla yapar, sonucu (ve ekran görüntüsünü) maddenin altına yazar; sonraki çevrim okur, `docs/bilgi/`'ye [DENEY] olarak işler ve maddeyi siler. Her madde: hangi test modu klasörü, oyunda nereye gidilir, neye bakılır, ne yazılır.

- **[DENEY 2026-11-28, geçti]** Sahibi oyunda altın etiketini denedi (`"Gold: {…}"`, oyuncunun altını): çalışıyor. Stamina etiketindeki sayı ayrıca bakılmadı.
- **Gizlilik sınavı (2026-11-28).** Bir savaşta düşmana ayakta ~25 m içinde görüş hattında yaklaş: "You have been
  seen!" çıkıyor mu? Eğilip (oyunun eğilme tuşu) 8 m'den uzakta kal: uyarı gelmemeli. Eğilme kitte `agent.crouch_mode`.
- **Envanter sınavı (2026-11-28).** Bir sahnede **R**: "Your party" penceresinde partindeki askerler, her satırda ad ve
  sayı (ör. "Swadian Recruit   x12") görünüyor mu? X ve Esc kapatıyor mu? Askerin varsa sayılar doğru mu?
- **Ekran arka planı, X ve Esc (2026-11-28, sahibinin bildirdiği iki eksik).** K (hesap makinesi), U (Excel), Numpad 1
  (telefon): her ekranın arkasında koyu bir panel var mı, köşedeki **X** ekranı kapatıyor mu? Ekran açıkken **Esc**:
  oyunun duraklatma menüsü açılmadan yalnız ekran mı kapanıyor? Ekran kapalıyken Esc yine duraklatma menüsünü açıyor
  mu? (Bu, motorun `ti_escape_pressed` davranışının deneyidir; sonuç `docs/KNOWLEDGE.md`'ye [DENEY] olarak işlenecek.)
- **Telefon + düşen bildirimi (2026-11-28).** Bir savaşta ya da arenada: **Numpad 1** (sayı tuş takımında 1) sağda "- Phone -", canlı saat
  (saniye), ayakta kalan dost sayısı ve "Call medic" düğmesi. Yaralıyken düğmeye bas: can doluyor mu, mesaj çıkıyor mu?
  Esc kapatır. Biri düşünce sol altta "<ad> is down" yazıyor mu? Sonucu yaz.
- **Excel sınavı (2026-11-28).** Launcher'da `alex`, bir sahnede **U**: 4×4 sayı kutusu, sağda satır toplamları,
  altta sütun toplamları, sağ altta genel toplam. Birkaç kutuya sayı yaz (tıkla, yaz, Enter ya da ok tuşları):
  toplamlar hemen değişiyor mu? Esc → kaydet → oyundan çık → yükle → L: sayılar duruyor mu? Sonucu yaz.
- **Hesap makinesi sınavı / ekran (2026-11-28).** Launcher'da `alex`, bir sahnede **K**: ortada 4×4 tuş (0-9,
  + - * / = C) ve üstte "0" çıkmalı; fare imleci görünüyor mu? `1 2 + 3 =` → 15, `C` → 0, Esc kapatır, sonra
  Friends/Foes yazısı geri gelmeli. Bölme tam sayı gösterir (7/2 → 3). Ne gördüğünü (ekran görüntüsüyle) yaz.
- **Sıralama sınavı / liste (2026-11-28).** Launcher'da `alex`, Praven sokağında (ya da herhangi bir sahnede) **J**
  tuşuna bas: sol altta "Random:" altında 10 karışık sayı, "Sorted:" altında aynı sayılar küçükten büyüğe çıkmalı.
  Birkaç kez bas (her seferinde yeni sayılar). Kaydet → yükle → J yine çalışıyor mu? Sonucu buraya yaz.
- **[DENEY 2026-11-28, geçti]** Savaş sayacı (`features/headcount.uw`, `for a in agent where …`): sahibi oyunda
  "Friends/Foes" yazısını gördü, çalışıyor. İlk denemede görünmemesinin nedeni PATH'teki eski uw'ydi (düzeltildi).
- **D5 canlı etiket (2026-11-28).** `features/stamina.uw` içinde `label = "Stamina: {player.agent.stamina}"` yazıp
  `uw build examples/alex` (PATH'teki uw güncel olsun: `cargo install --path crates/uw_cli`). Savaşta Alt ile koş: etiket
  sayısı çubukla birlikte azalıyor mu, dinlenince artıyor mu, envanter açıp kapayınca etiket doğru mu? Sonucu buraya yaz.
- **Alex D4a: sonraki deneme parçaları (2026-11-22 denemesinin devamı).** İlk deneme geçti (aşağıda "Bilinen hatalar"
  ve `docs/KNOWLEDGE.md`). Bakılmayanlar: Tab ile başka sahneye geçince çubuk orada da var mı; haritada kaydet → yükle →
  şehre gir, hâlâ çalışıyor mu; ekranda kırmızı hata satırı çıkıyor mu (çıktıysa metni).
- **`dialog … first_meeting` oyunda (T-102, yeni).**
  1. `crates/uw_cli/tests/golden/dialog_first_meeting/input.uw` içindeki `mod …` ve `dialog king_harlaus first_meeting { … }` satırlarını kendi test modunun `.uw` dosyasına kopyala (`mod` satırına kendi mod adını yaz).
  2. `uw build <mod klasörü>` ile derle; çıktıda hata olmamalı. Kit "Output token not found" ya da "INPUT TOKEN NOT FOUND" basarsa buraya yaz.
  3. Modu Warband başlatıcısında seç, yeni oyun aç, karakteri yarat.
  4. Swadya kralı **King Harlaus**'u bul (Swadya'da, Praven çevresinde dolaşır), yanına git ve konuş.
  5. **İlk konuşmada** Harlaus "Who are you, stranger?" demeli; Native'in "Do I know you?" satırı **hiç** çıkmamalı.
  6. Seçenekler: "Just a traveller." her zaman; "I wish to serve you." yalnız şöhret 300 ve üzeriyse (yeni karakterde görünmez). "Just a traveller." seçilince konuşma kapanmalı, haritaya dönmeli (karşılaşma menüsünde asılı kalırsa yaz: satırlarda `$g_leave_encounter` yazılmıyor).
  7. Şöhreti 300'e çıkar (konsol/hile menüsü ya da bir test fn'i ile `player.renown += 300`), tekrar konuş: ikinci seçenek görünmeli ve seçince mesaj günlüğünde "He nods." yazmalı.
  8. Bir kez daha konuş: bu satırlar artık çıkmamalı (ilk tanışma geçti), Native'in lord satırları gelmeli.

- **`area` + `on enter` oyunda (T-109, yeni).**
  1. Kendi test modunun `.uw` dosyasına şu satırları kopyala (`mod` satırına kendi mod adını yaz);
     bölge Praven'in yanındadır (Praven merkezi `(-96, 26.4)`, `module_parties.py:82`):
     ```
     area praven_test [(-100, 22), (-92, 22), (-92, 30), (-100, 30)]

     on enter praven_test {
         say("@Bolgeye girdin.")
     }
     ```
  2. `uw build <mod klasörü>` ile derle; çıktıda hata olmamalı. Üretilen
     `module_simple_triggers.py` içinde aralığı `0.25` olan yeni bir tetik görünmeli.
  3. Modu Warband başlatıcısında seç, yeni oyun aç ve karakteri yarat. Praven'in yanına git
     (hile menüsü ya da haritada yürüyerek).
  4. Haritada `x=-100…-92`, `y=22…30` dikdörtgenine **yürüyerek gir**: "@Bolgeye girdin." mesajı
     bir kez görünmeli.
  5. İçeride kal ve bir saat bekle: mesaj **tekrar etmemeli**.
  6. Dikdörtgenden çık, sonra tekrar gir: mesaj bir kez daha görünmeli.
  7. Mesaj hiç görünmezse ya da içeride kaldıkça tekrarlarsa buraya yaz (girdiğin oyun saatini de yaz).




## Bilinen hatalar

- **[ACİL, veri kaybı, Büyük Meclis 2 buldu 2026-11-29] UW listeleri Native'in asker ilişkileriyle çakışıyor.** Listeler
  kitin ilk askerinde, `trp_player`'da (`crates/uw_core/src/lower/mod.rs:814-824`; Alex'te slot 173-253, `examples/alex/slots.lock`).
  Native `slot_troop_relations_begin = 0` (`module_constants.py:953`) ile her askerin N numaralı slotunu N numaralı askerle
  ilişkisine ayırıyor (`module_scripts.py:40388-40389`); yoldaşlar id 194+, lordlar 216+. Yoldaş/lord ilişkisi değişince
  UW listesi ezilir, UW listeye yazınca ilişki bozulur; ikisi de kayda gider. `var troop.x` alanları da aynı risk altında
  (taban yalnız adlı `slot_troop_*` sabitlerine göre seçiliyor). Çözüm meclis kararında (yeni ROADMAP A0): UW'nin kendi gizli
  depo askeri + hesaplanan aralıklara (`*_begin + id`) karşı tarama testi. Düzeltilene kadar yeni liste/alan eklenmez.
- **[Büyük Meclis 2 buldu] Metin ve konum yazmaçları Native'le paylaşılıyor.** UW `s60-67` ve `pos56-63`'ü "kendi" sayıyor
  (CORE-v0 §4/§6), ama Native `s60-67`'yi 182, `pos60-63`'ü 33 satırda kullanıyor (diyalog hazırlık satırları `s64-67`'ye
  hitap yazar, `module_dialogs.py:152-162`). `talk` satırında hitap metni bozulabilir. Yalnız `reg52-59` gerçekten boş.

- **[DENEY SONUCU 2026-11-29, sahibi, yeni oyun, `alex`] İlk gözlemler (süzgeçsiz; sınıflandırma Claude'un tahmini,
  doğrulanacak):**
  1. **Praven'de başlamıyor:** isim/stat ekranı ve yüz editörü yine çıkıyor. `main.uw` `start_game_0`'ı "hemen dönerek"
     atlamayı varsayıyor; çalışmıyor. **Büyük olasılıkla sistemsel** (çekirdek dilde Native akışını kesme/ezme
     `disable`/`override` yok, `to_patches` "D4b not built" diyor). Kök neden + genel çözüm gerekir.
  2. **Yarış bayrakları yere oturmuyor** (oyuncunun yüksekliğinde kalıyor). **Mod kodu hatası** (`race.uw`): kitin
     `position_set_z_to_ground_level`'i (`pos.z_to_ground_level`) kullanılmadı. Dil yapabiliyor.
  3. **Köy menüsünde "Build a mill" görünmüyor** (500+ altın varken). **Belirsiz:** koşul (`has_mill(global.current_town)`,
     `$current_town` köyde dolu mu), seçeneğin sona eklenmesi (Native `village` menüsünde 21+ seçenek; motorun menü
     seçeneği sınırı var mı [HİPOTEZ]) ya da derleme. Derlenmiş `menus.txt` ve oyun içi debug ile bakılacak.
  4. **"You have been seen" her yerde** (şehirde gezerken, diyalogda bile). **Mod kodu + tasarım:** `stealth.uw` her görevde
     çalışıyor ve "düşman" diye `not a.is_ally` sayıyor (kasaba halkı da müttefik değil). Dil bunu yapabilir (takım/düşman
     testi, `when`, sahne koşulu); sahibinin "sistemler koşula bağlı, kütüphane gibi" ilkesine göre yeniden yazılmalı.
  5. **C (karakter ekranı) ile isim değiştirilebiliyor.** Büyük olasılıkla **Native davranışı** (Warband oyuncu adını oradan
     değiştirtir), UW'nin değil. Doğrulanmalı; isteniyorsa genel yol: o ekranın davranışını kesmek (kit olanağı var mı araştır).
  Sahibinin kuralı: bundan sonra **her yol haritası durağından sonra ayrıntılı tarama** (oyun + kod), gerekirse bütün limitle.
- **Qwen denetimi (2026-11-29) kalan maddeler.** P0 (`or`) ve P1 (`if/else` gövde sızıntısı) düzeltildi, P2/P3 (README
  sayıları, `--help` örneği) yapıldı. Kalanlar: **P4** `kit-meta/aciklama` için kalıcı test: kit imzasındaki fiil ile Türkçe
  `kisa` fiili karşıt mı (`add/remove`, `get/set`, `enable/disable` …), çelişki `cargo test`'i kırsın. **P5** metin sayı
  yazmacını ifade başına 52'den say (aşağıdaki "kilit büyüyebilir"). **P6** mantık altın testlerini (`and_or_not`,
  `if_else_chain`) çekirdek dile de yaz; aynı doğruluk tablosu iki ön yüzde koşsun. Ayrıca `cond_not` çok koşullu
  durumda aynı `this_or_next` kuralıyla gözden geçirilmeli.
- **[DÜZELTİLDİ 2026-11-28, oyunda denenecek] Ekran yazıları birbirine karışıyordu (telefon).** Neden: boş metin
  (`ui.text("")`). Kit boş hızlı metni `quick_strings.txt`'e metinsiz satır olarak yazıyor, sonraki adım o satırı atıyor,
  ondan sonraki her metin bir numara kayıyordu (her satır bir sonrakinin metnini gösterdi; "100" HUD'un aynı
  yazmaçtaki dayanıklılığıydı). Artık boş metin `str_clear` ile boşaltılmış yazmaç. Ayrıca hızlı metin ve global
  değişken sırası `quick_strings.lock`/`variables.lock`'ta tutuluyor (kayıt uyumu). Yeni kurulum oyunda (`alex`).
  **Sahibi için:** numpad 1 ile telefonu aç: saat saymalı, "Friends up" dost sayısını göstermeli, düğmede "Call medic"
  yazmalı, basınca sohbete "The medic patched you up." gelmeli. Numpad 2 (yeni not sınavı): her basışta
  "Notes of <adın>: first, 2, 3…" uzamalı; kaydet, çık, kaydı aç, yine bas: not kaldığı yerden sürmeli.
- **[DENEY 2026-11-29] Kamp sınavı (`features/camp.uw`).** Haritada "Camp" düğmesi → listenin sonunda "Set up a camp here"
  → yeni menü "You pitch your tents… Nights spent in camp: 0" → "Rest until morning (8 hours)": harita döner, saat 8 saat
  ilerler (5x hız); yeniden kamp kurunca sayı 1 olmalı. "Break camp" haritaya döner.
- **[DENEY 2026-11-29] Bina sınavı (`features/mill.uw`).** 500 dinardan çok altınla bir köye gir: menünün sonunda
  "Build a mill here (500 denars)" → altın 500 azalır, mesaj gelir, seçenek o köyde kaybolur (başka köyde görünür).
  Ertesi gün "Your 1 mill(s) paid 20 denars." Kaydet, yükle: seçenek o köyde yine görünmemeli.
- **[DENEY 2026-11-29] Sinematik sınavı (`features/cinema.uw`).** Bir sahnede numpad 3: kamera arkandan 4 m yukarı çıkar,
  6 saniye ileri kayar, ekranda "Chapter I - The Road to Praven" yazar; sonra yazı kaybolur, kamera yarım saniyede sana
  döner. Bakılacak: kamera modu 1 gerçekten betikle mi oynuyor (DENEY), yazı kapanıyor mu.
- **[DENEY 2026-11-29] Yeni asker (`features/guards.uw`).** Yeni oyunda partinde 5 "River Guard" olmalı (Swadian
  Recruit'in kopyası, adı farklı). Bakılacak: parti ekranında adı ve çoğulu, yükseltme ağacında görünüp görünmediği.
- **[DENEY 2026-11-29] Dost selamı (`features/friend.uw`).** İlişkin 10'un üstünde olan bir lordla konuş: Native'in
  selamı yerine "Ah, <adın>, my friend! It is good to see you." gelmeli, sonra lordun olağan seçenekleri. İlişkisi düşük
  lordda Native'in kendi selamı. (İlişkiyi hile menüsüyle ya da görevle yükseltebilirsin.)
- **[DENEY 2026-11-29] VN sınavı (`features/story.uw`).** Bir sahnede numpad 6: altta koyu panel, solda Borcha'nın portresi,
  adı, bir satır ve iki düğme. "Lead the way." → yeni satır; "I can manage alone." → başka satır, oradan "Wait, come back!" ile
  geri dönülür; "Thank you."/"Goodbye." kapatır. Bakılacak: portre görünüyor mu, boyutu (kitin `overlay_set_size` ile ayarlanır).
- **[DENEY 2026-11-29] Yarış sınavı (`features/race.uw`).** Bir sahnede numpad 4: önünde 30 m arayla üç bayrak çıkar, "Go!"
  yazar. Sırayla bayrakların 3 m yakınından geç ("Flag 1 of 3" …), sonunda "Finished in N seconds!". Numpad 5: en iyi beş süre
  (boşlar 0), Esc kapatır. Bakılacak: bayraklar doğru yönde mi (oyuncunun baktığı yön), bayrak yere gömülü/havada mı.
- **[DENEY 2026-11-29] Ağaç kesme (`features/tree.uw`).** Bir sahnede numpad 7: 3 m önüne ağaç çıkar (üstünde can çubuğu).
  Silahla vur; can bitince ağaç yana yatar (2 sn), "Timber! +5 wood (5 in all)." Bakılacak: vuruş canı düşürüyor mu,
  devrilme yönü, çok ağaçta odun sayısı.
- **Hızlı metin kilidi büyüyebilir (düşük, 2026-11-28).** Metindeki sayı yazmacı (`reg52..59`) derleme boyunca döner;
  başka dosyaya metin eklenince aynı metin başka yazmaçla yeni bir hızlı metin olur ve `quick_strings.lock` sona ekler
  (eskisi kalır). Zararsız ama kilit her değişiklikte birkaç satır büyür; yazmacı ifade başına 52'den saymak çözer.
- **Sınav tuşları oyunla çakışabilir** (sahibi: P). Çakışırsa sınav dosyasındaki `key.pressed(…)` harfini değiştir.

- **Yeni dil: sabit içine yazılmış süre ifadede kullanılamıyor (düşük).** `const REST = 2 seconds` tanımlayıp
  `mission.time + REST` yazmak yerine `2 seconds` doğrudan yazılıyor; `const` süre genişlemesi D5'te kontrol edilecek.
- Dil tarafında ders: `while` blokları arası sıra dosya adına bağlı; belgede açıkça söylenmeli.

Biçim: belirti · nasıl tekrarlanır · tahmin edilen neden · önem (yüksek/orta/düşük).


- **`--debug` kodu okunaksız (düzeltildi 2026-11-15, oyunda denenecek):** artık `uw: menu-start-phase-2` (sarı) yazmalı ve oyunun mesaj günlüğünde de kalmalı. Dene: `uw build examples/praven_start --debug`, oyunda yeni oyun aç, menüde sarı satırı ve log penceresini kontrol et.

## Sınırlar

Hata değil, bilinen kısıt.

- Derleme için Python 2.7 gerekir (kit onunla çalışır).

- **`kit-meta/aciklama` güvenilir değil (2026-11-28, sahibi buldu).** `troop_add_gold` için "altın eksiltir" yazıyordu
  (kit: ekler), `guven: yuksek` işaretliydi; düzeltildi. Açıklamalar bir model tarafından yazılmış; başka ters/yanlış
  kayıt olabilir. Yapılacak: açıklamayı kitin imza yorumuyla (`header_operations.py`) karşılaştıran bir denetim
  (ör. add/remove, get/set, increase/decrease karşıtlıkları); şüpheli kayıtlar listelensin.

## Sahibinin doldurduğu deney turu (2026-11-29 öğleden sonra), sözcüğü sözcüğüne

> İşlendi: KNOWLEDGE [DENEY 2026-11-29b], ROADMAP A8.1–A8.7.

## Denenecekler

Sonuç satırına örneğin şunu yaz: `çalıştı` ya da `çalışmadı: düğmeye basınca hiçbir şey olmadı`.
İstersen ekran görüntüsünün dosya adını da ekle.

### 1. Telefon — savaşta ya da arenada Numpad 1

Beklenen: sağda "- Phone -" yazan kutu, çalışan saat, dost sayısı, "Call medic" düğmesi (yaralıyken basınca can dolar
ve mesaj gelir). Biri yere düşünce sol altta "<ad> is down" yazar. Esc kutuyu kapatır.
**Sonuç:**  çalıştı

### 2. Not defteri — Numpad 2

Beklenen: her basışta "Notes of <adın>: first, 2, 3…" diye uzar. Kaydet, çık, kaydı yükle: kaldığı yerden sürer.
**Sonuç:**  çalıştı

### 3. Kamp — dünya haritasında "Camp" menüsü → "Set up a camp here"

Beklenen: "Nights spent in camp: 0". "Rest until morning" 8 saat ilerletir; tekrar kampa girince sayı 1 olur.
"Break camp" haritaya döner.
**Sonuç:** çalıştı: ama karakter dumduz durdu yani orjinal oyundaki gibi bi karakterimizin haritadakitemsilikarakteri kamp olmadı (yani kamp yapıldı ama görsel olarak olmadı)

### 4. Sinematik — sahnede Numpad 3

Beklenen: kamera 4 m yukarı çıkar, 6 saniye ileri kayar, ekranda "Chapter I - The Road to Praven" yazar, yazı kaybolur,
kamera geri döner.
**Sonuç:**  kısmen çalıştı: kamera çalıştı (ama ard arda numpad 3 e basarsan baştan başlıyo var olan inerrupt olup) ama yazı gelmedi ve sorun mu bilmiyrum ama karakterimiz hareket edebiliyordu kamera hareketi sirasında hala wasd ve mosue ile filan kontrol edebiliyordum

### 5. Konuşma kutusu — sahnede Numpad 6

Beklenen: altta bir panel, Borcha'nın portresi, adı ve sözü, iki düğme ("Lead the way." / "I can manage alone.").
Düğmeler farklı cevaba götürür; "Wait, come back!" başa döndürür. Portrenin boyutu düzgün mü, ona da bak.
**Sonuç:**  kısmen çalıştı: yani portre yüz yerinedirekt tum karakterin vucudunu boydan koyduve biraz kaymıştı konumu, yazılar ve butonlar çalışıyordu, arkaplan mavimsi bi renkteydi, şimdi biz o şeyi illa renk mi yapıcaz? yani ben kendim bi yarı transparanbi diyalog kutusu yapıp koyamaz mıydım mesela dil buna izin veriyomu bunu bilmiyorum

### 6. Dost selamı — ilişkin 10'dan yüksek bir lordla konuş

Beklenen: "Ah, <adın>, my friend!…" diye selamlar. İlişkin düşük bir lord oyunun normal selamını verir.
**Sonuç:** kısmen çalıştı: yani evet ilişkim yuksek olunca hepsi bi cumle ile başlıyo ama bu cumle şuydu: "Hanımım, evliliğimizi dört gözle bekleyorum, uygun bir ziyafet verecek vakti bulur bulmaz törene başlayabiliriz." sanırım bir kayma filan oldu (ilişkim 10 dan yuksek olan 2 lordla konustum ikisi de bunu dedi istisnasız yani çalışıyor ama yanlış şeyi diyorlar)

### 7. Yeni asker — yeni oyunun başında parti ekranı

Beklenen: partinde 5 "River Guard" var. Adı ve çoğulu doğru mu, yükseltme ağacında görünüyor mu, bak.
**Sonuç:** çalıştı: 5 tane var ve yukseltince svadyalı milis oldular

### 8. Ağaç kesme — sahnede Numpad 7

Beklenen: 3 m önünde bir ağaç ve can çubuğu çıkar. Vurdukça can azalır, bitince ağaç yana devrilir,
"Timber! +5 wood (5 in all)." yazar.
**Sonuç:** çalışmadı: evet ağaç çıktı ama zaten yan yatmışşekilde vurulamaz bir ağaç çıktı yani sanırım son evresi spawnlandı direkt çunku direkt onume yan yatmış bi ağaç çıktı ve can barı yoktu yani

### 9. Hesap makinesi — K tuşu

Beklenen: 4×4 tuşlu bir hesap makinesi, üstte "0". `1 2 + 3 =` → 15, `C` → 0, `7 / 2 =` → 3. Fare imleci görünür.
Esc kapatır; kapanınca ekrandaki dost/düşman sayısı geri gelir.
**Sonuç:** kısmen çalıştı: yani ui'si kötü olsa ve bazentıkansa filan da çalışıyo (kötülügün nedeni uwlang kodu sanırım derleyicide sıkıntı olmayabilir)

### 10. Tablo (Excel gibi) — U tuşu

Beklenen: 4×4 kutu; bir kutuyu değiştirince satır, sütun ve genel toplam hemen değişir. Esc ile kapat, kaydet, çık,
yükle, tekrar aç: sayılar duruyor.
**Sonuç:** çalıştı

### 11. Sıralama — J tuşu

Beklenen: "Random:" altında 10 sayı, "Sorted:" altında aynı sayılar küçükten büyüğe. Her basışta yeni sayılar.
Kaydet-yükle sonrası da çalışır.
**Sonuç:** çalıştı

### 12. Envanter — sahnede R tuşu

Beklenen: "Your party" penceresi, askerler adı ve sayısıyla ("Swadian Recruit   x12"). X ve Esc kapatır.
**Sonuç:** çalıştı

### 13. Ekranları kapatma — hesap makinesi (K), tablo (U) ya da telefon (Numpad 1) açıkken

Beklenen: arkada koyu bir panel, köşede X; X ekranı kapatır. Ekran açıkken Esc yalnız ekranı kapatır (oyunun duraklatma
menüsü açılmaz); ekran kapalıyken Esc duraklatma menüsünü açar.
**Sonuç:** çalıştı



Sorunları da yazayım, gordugum kadarıyla bunları tespit ettim:
1- oyuna başladığımızda karakter stat verme ve isim girme ekranı geliyot, isimi ne girersek girelim oyun baında alex oluyor zaten ama sonra tekrar C ye basınca karakter menusu açılınca oyundaki ismi değiştirebiliyoruz saçma bir şekilde ve isim değişmiş oluyor
2- oyunun başındaki akışta statların oldugu o karakter ekranından sonra yüz yapma editoru menusu geliyor burda da yuz yapmak bir işe yaramıyor bizim yazdığımız const yuz ifadesi eziyor ama yine de bu menu de çıkıyor normalde uwlang ile bunu engellemeye çalışırken yani akışlarda eksiğimiz olabilir kontrolumuz tam değil sanırım
