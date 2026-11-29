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


## Sahibinin doldurduğu 2. deney turu (2026-11-29 akşam)

Aşağısı `docs/CHECKUP.md`in sahibince doldurulmuş hâli, sözcüğü sözcüğüne (commit 444e0b4 sonrası).

# Oyunda denenecekler

**Bu sayfa soru sormuyor.** Burada senin oyunda deneyeceğin şeylerin listesi var. Her maddeyi dene, altındaki
**Sonuç:** satırına ne gördüğünü yaz. Bu kadar. Sonuçları bir sonraki oturum okuyup işler.

## Başlamadan önce

1. Warband launcher'ında **alex** modunu seç (29 Kasım akşamı yeniden kuruldu; içinde 8 düzeltme var).
2. **Yeni oyun** aç. Eski, önemli bir kaydını kullanma: bugünkü derleyicide kaydı bozabilen bilinen bir hata var
   (yol haritasının ilk kod durağı A0'da düzelecek).
3. Karakter yaratma ekranı ve yüz editörü yine çıkacak; bu biliniyor (aşağıda "Henüz düzelmeyenler" 1). Geç ve oyuna gir.
4. Bir tuş oyunun kendi kısayoluyla çakışırsa sonuç satırına "tuş çakıştı" yaz, yeter.
5. Bir madde birden çok soru soruyorsa (a), (b), (c) diye ayrıldı: her birine ayrı cevap yaz.

## Denenecekler

Sonuç satırına örneğin şunu yaz: `çalıştı` ya da `çalışmadı: düğmeye basınca hiçbir şey olmadı`.
İstersen ekran görüntüsünün dosya adını da ekle.

**Not — renkler bu turda düzelmedi:** ekranların arka plan ve yazı renkleri derleyicideki bir hata yüzünden
mavimsi/koyu çıkıyor (aşağıda "Henüz düzelmeyenler" 4). Bu turdaki denemelerde **renge bakma**; yalnız şekle, konuma ve
davranışa bak.

### 1. Kamp simgesi — dünya haritasında "Camp" menüsü → "Set up a camp here" → "Rest until morning (8 hours)"

Önceki bildirimin: "Kamp kuruluyor ama haritadaki simge kampa dönmüyor. (bunu uw dosyalarında yapabilmeliyiz sorun kampa
donmeemsi değil endişem bunun dilde karşılığı olmaması, yani istersek oraya şehir simgesi bile koyabilmeliyiz)".
Ne değişti: kamp artık oyunun kendi "kampta" durumunu açıyor; simgeyi oyunun kendisi kampa çeviriyor.
Beklenen:

- (a) Dinlenme sürerken haritada senin partinin simgesi **çadır/kamp** simgesine döner (atlı ya da yaya adam simgesi değil).
- (b) 8 saat bitince simge kendiliğinden eski hâline (adam ya da atlı) döner.
- (c) "Set up a camp here" → "Break camp" dersen haritada simge normal kalır, kamp simgesi takılı kalmaz.
- (d) Tekrar kampa girince "Nights spent in camp: 1" yazar (sayı bozulmadı mı).
  **Sonuç (a):** çalıştı
  **Sonuç (b):** çalıştı
  **Sonuç (c):** çalışmadı:burda br handikap var set up camp here diyip 8 saat bekle diyen seçenekle çadır kurunca ve çıkmak için haritada biyere dokununca o kamp menusu gelmiyor yani break camp diyemiyoruz adam direkt normal haline donup yuruyo haritada
  **Sonuç (d):** çalışmadı: kamp kurunca orda bi kamp çadırı ile kamp kurmuyoruz şuan sadece bekliyoruz yani bir kamp inşaa etme kurma olmuyor ne amaçlandı tam emin deiilim yani iyi mi kotu mu oldu bilmiyorum ama dediğin şekilde olmadı yani

### 2. Ağaç kesme — sahnede (kasaba sokağı ya da savaş) Numpad 7

Önceki bildirimin: "Ağaç devrik doğuyor, can çubuğu yok, kesilemiyor."
Ne değişti: devrik ağaç modeli yerine ayakta bir ağaç modeli; ağaç artık oyunun "yıkılabilir, hareket edebilir" nesnesi.
Beklenen:

- (a) 3 m önünde **dik duran** bir ağaç çıkar (yerde yatan kütük değil).
- (b) Ağaca bakınca ya da vurunca bir **can çubuğu** görünür.
- (c) Kılıçla vurdukça can azalır; bitince ağaç yana devrilir (iki saniyede) ve "Timber! +5 wood (5 in all)." yazar.
- (d) İkinci bir ağaç dikip kesince "(10 in all)" yazar.
  **Sonuç (a):** çalıştı: bu sefer dik bir ağaç geldi
  **Sonuç (b):**  çalışmadı
  **Sonuç (c):** çalışmadı: hem el ile hem başlangıçtaki kılıç ile vrudum her açıdan ama çalışmadı ağaç normal bir ağaç gibiydi yani etkileşime girilmiyodu
  **Sonuç (d):** çalışmadı

### 3. Sinematik — sahnede Numpad 3

Önceki bildirimin: "Sinematik: yazı çıkmıyor; tuşa tekrar basınca baştan başlıyor; kamera hareketinde karakter kontrol
edilebiliyor."
Ne değişti: oynarken tuş artık yok sayılıyor; çekim boyunca karakter oyunun "ara sahne" ayarıyla donduruluyor.
"Chapter I" yazısı bu turda düzelmedi (renk hatası; aşağıda "Henüz düzelmeyenler" 4), ona bakma.
Beklenen:

- (a) Kamera arkandan 4 m yukarı çıkar ve 6 saniye ileri kayar, sonra normal kameraya döner.
- (b) Kamera kayarken Numpad 3'e tekrar basarsan **hiçbir şey olmaz**: çekim yarıda kesilip baştan başlamaz.
- (c) Kamera kayarken W/A/S/D'ye basınca karakterin **yürümez**. (Fareyle bakış yönü değişiyor mu, onu da yaz.)
- (d) Çekim bitince karakterini yine normal yürütebiliyorsun (donmuş kalmadı).
- (e) Çekim bittikten sonra Numpad 3 çekimi yeniden başlatır.
  **Sonuç (a):** çalıştı
  **Sonuç (b):**  çalıştı
  **Sonuç (c):** çalışmadı: sinematik esnasında karakter harkeet ettirilebiliyodu,ve ayrıca sinematik bitince karakter yerinden kıpırdayamıyodu yani saçma oldu karakter yuruyo ama hareket etmiyo yurume animasyonu var ama yerinde sayıyo gibi bi olay oldu
  **Sonuç (d):** çalışmadı: donmadı ama aynı yere sabitlenmişti
  **Sonuç (e):**  çalıştı: ama sorun şu ki yazı gelmedi yine eğer duzelttigini dusunuyosan yazı duzelmedi gelmedi

### 4. Konuşma kutusu portresi — sahnede Numpad 6

Önceki bildirimin: "Konuşma kutusu: portre yüz yerine tüm gövde, konumu kaymış, arka plan mavimsi."
Ne değişti: portre için oyunun kendi ekranlarında kullandığı **yüz/omuz portresi** seçildi. Arka plan rengi bu turda
düzelmedi (renk hatası).
Beklenen:

- (a) Sol altta Borcha'nın **yüzü ve omuzları** görünür (tüm gövde değil).
- (b) Portre kutunun içinde mi, taşıyor ya da kayık mı? Nerede durduğunu kısaca yaz (ör. "kutunun solunda, biraz aşağıda").
- (c) Ad, söz ve iki düğme ("Lead the way." / "I can manage alone.") hâlâ çalışıyor; "Wait, come back!" başa döndürüyor.
  **Sonuç (a):** çalıştı
  **Sonuç (b):** çalışmadı:yazıların oldugu sağ tarafa taşıyor portre
  **Sonuç (c):** çalıştı

### 5. Yarış bayrakları — sahnede Numpad 4

Önceki bildirimin: "Yarış bayrakları yere oturmuyor, oyuncunun boyu yüksekliğinde duruyor."
Ne değişti: her bayrak dikilmeden önce yere indiriliyor.
Beklenen:

- (a) Önünde 30 m arayla 3 bayrak çıkar ve direkleri **yere değer** (havada asılı değil).
- (b) Eğimli bir yerde (tepe, yokuş) denersen bayraklar yine toprağa oturur.
- (c) Bayrakların yanından sırayla geçince yarış süren gösterilir; Numpad 5 en iyi beş süreyi sırayla gösterir (bozulmadı mı).
  **Sonuç (a):** çalıştı
  **Sonuç (b):** çalıştı
  **Sonuç (c):** çalıştı: (bundan ayrı ama bişey fark ettim karakter ata biniyo mu kontrolu var mı çunku atın ustunde harekete ederken alt a basınca stamina azalıyo da kosmamasına ragmen veya atın kosmamasına ragmen. karakter sonucolarak hareket ediyodiye buyuk ihtimale)

### 6. Değirmen — bir köyün menüsünde

Önceki bildirimin: "Köy menüsünde 'Build a mill' görünmüyor."
Ne değişti: değirmen artık **300 dinar** (Alex 300 dinarla başlıyor; eskiden değirmen 500 istiyordu).
Beklenen:

- (a) Köy menüsünün sonunda "Build a mill here (300 denars)" seçeneği görünür (en az 300 dinarın varken).
- (b) Seçince "Your mill turns by the river…" yazar ve altının 300 azalır.
- (c) Aynı köye tekrar girince seçenek **yoktur** (o köyde değirmen zaten var).
- (d) Bir gün geçince "Your 1 mill(s) paid 20 denars." yazar ve 20 dinar gelir.
- (e) Kaydet, çık, yükle: o köyde seçenek yine yok, günlük 20 dinar sürüyor.
  **Sonuç (a):**çalışmadı: eskidende karaktere para verince yine gozkumuyordu şimdi de gozukmuyor, parayı 10 bin yaptım yien gozukmuyor
  **Sonuç (b):**çalışmadığı için bilmiyorum
  **Sonuç (c):**çalışmadığı için bilmiyorum
  **Sonuç (d):**çalışmadığı için bilmiyorum
  **Sonuç (e):**çalışmadığı için bilmiyorum

### 7. "You have been seen" uyarısı — kasabada ve savaşta

Önceki bildirimin: "'You have been seen' uyarısı her yerde çıkıyor (şehirde, konuşurken de)."
Ne değişti: artık yalnız sana **düşman** takımdakiler seni görebilir; kasabalılar, muhafızlar, kendi askerlerin sayılmaz.
Beklenen:

- (a) Barışık bir kasabanın sokağında dolaşırken ve biriyle konuşurken uyarı **çıkmaz**.
- (b) Haydutlarla ya da düşman bir lordla savaşta, düşman 25 m içinde ve seni görebiliyorsa "You have been seen!" çıkar.
- (c) Aynı savaşta çömelirsen (oyunun kendi çömelme tuşu) düşman seni ancak 8 m'den görür: daha yakına sokulabilirsin.
  **Sonuç (a):**deneyemedimcok katmanlı bi test olur bu okadar ugrasamadm, ama şehirdeyken o uyarı surekli çıkmıyordu bu iyi bir şey sanırım
  **Sonuç (b):**deneyemedimcok katmanlı bi test olur bu okadar ugrasamadm
  **Sonuç (c):**deneyemedimcok katmanlı bi test olur bu okadar ugrasamadm

### 8. Dost selamı — ilişkin 10'dan yüksek bir lordla konuş (deney)

Önceki bildirimin: "Dost selamı doğru lordda çıkıyor ama yanlış cümleyi söylüyor (evlilik/ziyafet satırı)."
Ne değişti (deney): selamdan sonra konuşma artık oyunun "Anything else?" adımına gidiyor. Tahminimiz: lord senin selamını
söylüyor, sonra oyun **ikinci cümle** olarak kendi haber/ziyafet yorumunu ekliyordu. Bu deney bunu doğrular.
Beklenen:

- (a) Lord önce "Ah, <adın>, my friend! It is good to see you." der.
- (b) Bir tıkladıktan sonra lord "Anything else?" der ve senin seçeneklerin gelir; evlilik/ziyafet cümlesi **gelmez**.
- (c) Eğer evlilik/ziyafet cümlesi yine geliyorsa: (a)'daki "my friend" cümlesini hiç gördün mü, yoksa doğrudan o mu geldi? Yaz.
- (d) İlişkin düşük bir lord oyunun normal selamını verir.
  **Sonuç (a):**çalıştı
  **Sonuç (b):**çalıştı
  **Sonuç (c):**tam istenilen gibi çalıştı
  **Sonuç (d):**çalıştı

### 9. Bozulmadı mı — kısa kontroller (her biri ≤1 dk)

Bu değişikliklerden etkilenebilecek, daha önce çalışan şeyler:

- (a) Kamp mantığı: "Rest until morning" 8 saat ilerletiyor, saldırıya açık dinlenme sürüyor.
- (b) Ekran X/Esc: herhangi bir ekran açıkken Esc yalnız ekranı kapatıyor.
- (c) Telefon (Numpad 1) ve hesap makinesi (K) açılıyor (renklerine bakma).
- (d) Başlangıçta yeni oyun açılıyor ve hata mesajı çıkmıyor (yeni altın sayacı dosyan da derlemeye girdi).
  **Sonuç (a):**çalıştı: ama handikapları var yazdım onları da
  **Sonuç (b):**bi ekrandayken (öneğin hesap makinesi) escye basınca oyunun kendi duraklatma menusu geliyor
  **Sonuç (c):**çalıştı
  **Sonuç (d):** çalıştı (ama hala karakter ekranı ve yüz editoru çıkıyo ilkoyuna girişte ve karakter menusunde isim değiştirebiliyorum oyunun ortasında hala)

## Henüz düzelmeyenler (tekrar deneme gerekmez)

Hepsi yol haritasında; düzelince burada "tekrar dene" diye yeniden çıkacaklar.

1. Oyun Praven'de başlamıyor; stat/ad ekranı ve yüz editörü yine çıkıyor. Girdiğin ad ve yüz sonra koddakiyle eziliyor.
   **Neden henüz yok:** üç denemede bu iki ekran motorun kendi adımı çıktı; bir deney daha (A2) gerekiyor. Praven için
   bir aday düzeltme var (oyunun "şu anki kasaba" değerini Praven yapmak), o deneyle birlikte denenecek.
2. Karakter ekranında (C) ad yine değiştirilebiliyor. **Neden:** 1 ile aynı kök; birlikte çözülecek.
3. Haritada partiye **istediğin simgeyi** (ör. şehir simgesi) koymak. **Neden:** dilde bunun yolu var
   (`party.main_party.icon = map_icon.town`) ama derleyici bugün simge numarasını bozuyor (K-SİMGE). Kamp simgesi bu yoldan
   değil, oyunun kendi kamp durumundan geçtiği için bu turda çalışmalı (deneme 1).
4. Ekran renkleri: konuşma kutusunun ve hesap makinesinin arka planı mavimsi, sinematik "Chapter I" yazısı görünmüyor,
   hesap makinesinin görünüşü kötü. **Neden:** derleyici ekran kodundaki `#RRGGBB` rengini bozuyor (K-RENK; senin
   kodun doğru). Düzelince şunlar denenecek: (a) konuşma kutusu koyu gri, (b) hesap makinesi kahverengi-koyu,
   (c) sinematik yazısı beyaz ve görünür.
5. Hesap makinesinin düğmeleri ara sıra takılıyor. **Neden:** henüz bilinmiyor; renk düzelince tek bir denemeyle bakılacak
   (hangi tuş, kaç hızlı tık, takılınca Esc çalışıyor mu).

---

<sub>Ajanlar için: 29 Kasım öğleden sonraki 13 denemenin sonucu (8 çalıştı, 4 kısmen, 1 çalışmadı) işlendi; sahibinin
doldurduğu sayfa sözcüğü sözcüğüne `docs/arsiv/checkup-2026-11.md` sonunda, deney gerçekleri `docs/KNOWLEDGE.md`
[DENEY 2026-11-29b] ve "Oyun bulgularının sınıflanması". Eski bildirim numarası → bu sayfa: 10 → deneme 1 (+ düzelmeyen 3);
7 → 2; 8 → 3 (+ düzelmeyen 4c); 9 → 4 (+ düzelmeyen 4a); 3 → 5; 4 → 6; 5 → 7; 6 → 8; 1–2 → düzelmeyen 1–2; 11 → düzelmeyen 4b, 5.
ROADMAP sahipleri: 1–2 → A2/A8.7; 3 → A3; 4 → A4; 5 → A5; 6 → A8.1; 7 → A8.2; 8 → A8.3; 9 → A8.4; 10 → A8.5; 11 → A8.6;
K-RENK/K-SİMGE → A8 sonu "Dil/derleyici işleri". Bu turun düzeltmeleri: ROADMAP A8 "Sınav düzeltme listesi" 1–8
(`examples/alex/features/{camp,tree,cinema,story,race,mill,stealth,friend}.uw`), sahibinin onayıyla 2026-11-29.
Yeni deneme biçimi: numaralı başlık (ne ve hangi tuş) · "Beklenen:" · boş "**Sonuç:**" satırı (alt maddeler ayrı).
Yeni hata biçimi: belirti · nasıl tekrarlanır · tahmin · önem.<br>
**Sınıflama (2026-11-29, KARARNAMELER "Oyun bulgusu önce sınıflanır"; kanıt ROADMAP A2–A5, A8):** 1–2 [belirsiz] ·
3 [mikro] · 4 [mikro] · 5 [mikro] · 6 [belirsiz, büyük olasılıkla mikro; K2 bu satırda çürüdü] · 7 [mikro] · 8 (a) [makro K-RENK] /
(b, c) [mikro] · 9 portre [mikro], arka plan [makro K-RENK] · 10 kamp [mikro], "şehir simgesi" yolu [makro K-SİMGE] ·
11 görünüş [makro K-RENK], takılma [belirsiz]. Listeler: ROADMAP A8 sonu.</sub>


## Sahibinin doldurduğu 3. deney turu (2026-11-29 gece)

Aşağısı `docs/CHECKUP.md`in sahibince doldurulmuş hâli, sözcüğü sözcüğüne (commit 663c2fd sonrası).

# Oyunda denenecekler

**Bu sayfa soru sormuyor.** Burada senin oyunda deneyeceğin şeylerin listesi var. Her maddeyi dene, altındaki
**Sonuç:** satırına ne gördüğünü yaz. Bu kadar. Sonuçları bir sonraki oturum okuyup işler.

## Başlamadan önce

1. Warband launcher'ında **alex** modunu seç (29 Kasım gecesi yeniden kuruldu; 2. turun düzeltmeleri içinde).
2. **Yeni oyun** aç. Eski, önemli bir kaydını kullanma: bugünkü derleyicide kaydı bozabilen bilinen bir hata var
   (yol haritasının ilk kod durağı A0'da düzelecek; değirmen de bu hatadan, aşağıda).
3. Karakter yaratma ekranı ve yüz editörü yine çıkacak; bu biliniyor (aşağıda "Henüz düzelmeyenler" 1). Geç ve oyuna gir.
4. Bir tuş oyunun kendi kısayoluyla çakışırsa sonuç satırına "tuş çakıştı" yaz, yeter.
5. Bir madde birden çok soru soruyorsa (a), (b), (c) diye ayrıldı: her birine ayrı cevap yaz. Deneyemediğin alt maddeye
   "denemedim" yazman yeter.

## Denenecekler

Sonuç satırına örneğin şunu yaz: `çalıştı` ya da `çalışmadı: düğmeye basınca hiçbir şey olmadı`.
İstersen ekran görüntüsünün dosya adını da ekle.

**Not — renkler hâlâ düzelmedi:** ekranların arka plan ve yazı renkleri derleyicideki bir hata yüzünden mavimsi/koyu
çıkıyor (aşağıda "Henüz düzelmeyenler" 4). **Renge bakma**; yalnız şekle, konuma ve davranışa bak.

### 1. Kamp menüsüne dönüş — dünya haritasında "Camp" → "Set up a camp here" → "Rest until morning (8 hours)"

Önceki bildirimin: "set up camp here diyip 8 saat bekle diyen seçenekle çadır kurunca ve çıkmak için haritada biyere
dokununca o kamp menusu gelmiyor yani break camp diyemiyoruz adam direkt normal haline donup yuruyo haritada".
Ne değişti: dinlenme durunca (haritaya tıklayınca ya da 8 saat bitince) oyun artık **bizim kamp menümüzü** yeniden açıyor.
Beklenen:

- (a) Dinlenirken haritada partinin simgesi kamp simgesi (geçen tur çalışmıştı; bozulmadı mı).
- (b) Dinlenirken haritada bir yere tıkla: dinlenme durur ve "You pitch your tents beside the road. Nights spent in camp: 1."
  yazan **kamp menüsü** açılır (adam doğrudan yürümeye başlamaz).
- (c) O menüde "Break camp" de: haritaya dönersin, simge normal (adam/atlı), parti yürüyebiliyor.
- (d) 8 saati tıklamadan bekle: bitince yine kamp menüsü açılır.
  **Sonuç (a):** çalışıyo
  **Sonuç (b):** çalışıyo (sabah dinlenince de night spent diyo ve night değil saat olması lazım o saate bakıyo şuan)
  **Sonuç (c):** çalışıyo ama bi sorun var dinelnirken biyere tıklayı kamp menusune gelince ve tekrar dinlenmeye devam et dersen harita açılıp dinlenme moduna geçilirken karakter o tıkladığın yere biraz yuruuyp duruyo bi bug var
  **Sonuç (d):** evet

Bilgi (soru değil): geçen tur "kamp kurunca bir kamp çadırı kurmuyoruz, sadece bekliyoruz" dedin. Oyunun kendi kampı da
böyle: çadır nesnesi kurmaz, kamp simgesiyle bekletir. Haritada kalıcı bir çadır/kamp yeri istiyorsan bu yeni bir özellik;
partiye istediğin simgeyi verme yolu derleyici hatası yüzünden henüz bozuk ("Henüz düzelmeyenler" 3), o düzelince yazılır.

bilgiye cevap: onu biliyorum burdaki test biraz az anlamış isteimi ben dediğim gibi kampta gezilebilen yoldaşlarımızın oldugu bi kamp testi istemiştim ama test yazarı dumduz oyunun native kamp workflowunu yapmışnedense

### 2. Ağaç — teşhis denemesi (sahnede Numpad 7, sonra Numpad 8)

Önceki bildirimin: "hem el ile hem başlangıçtaki kılıç ile vrudum her açıdan ama çalışmadı ağaç normal bir ağaç gibiydi".
Ne değişti: ağaç henüz düzelmedi; nedenini bulmak için ağaca iki mesaj ve karşılaştırma için oyunun kendi kuklası eklendi.
Beklenen (ne görürsen yaz, hepsi bilgi verir):

- (a) Numpad 7: ağaç çıkınca sol altta "Tree ready: 300 hit points." yazıyor mu? (Başka bir sayı yazıyorsa onu yaz.)
- (b) Ağaca kılıçla vur: her vuruşta "Tree hit: … hit points left." yazıyor mu?
- (c) Numpad 8: önünde oyunun eğitimde kullandığı, kırılabilen bir **hedef tahtası** çıkar (oyunun kendi nesnesi). Ona vur: devriliyor mu?
  **Sonuç (a):** çalıştı: ama ağaç devrilince altı boşluk yani ağaç 3d model olarak altı kapalı değil mesh olarak altı açık içi gozukuyo 3d modelin
  **Sonuç (b):** çalıştı (300 ready dedi ama ilk vruduğumda yine 300 kaldı dedi sonra azaldı yaniilk vurusu algıladı ama canı azaltmadı buyuk ihtimalle mikro hata)
  **Sonuç (c):** evet çalıştı: ama num8 deki heedefin her tarafına bakında tahrip edilebilr hedef derken ağaçta sadece belli bi açıyla baknca oluyo hitpoint farlılığından filan sanırım

### 3. Sinematikte karakter donması — sahnede Numpad 3

Önceki bildirimin: "sinematik esnasında karakter harkeet ettirilebiliyodu,ve ayrıca sinematik bitince karakter yerinden
kıpırdayamıyodu ... yurume animasyonu var ama yerinde sayıyo".
Ne değişti: geçen tur "dondur" ve "çöz" ters verilmişti (oyunun kendi açıklaması yanıltıcı; oyunun düğün sahnesinden doğrusu
bulundu). Şimdi çekim başlarken dondurur, bitince çözer.
Beklenen:

- (a) Kamera kayarken W/A/S/D'ye basınca karakter **yerinden gitmez** (yürüme hareketi yapsa bile ilerlemez).
- (b) Çekim bitince karakterini normal yürütebiliyorsun: ilerliyor, yerinde saymıyor.
- (c) Kamera ve "oynarken tuş yok sayılır" hâlâ çalışıyor (bozulmadı mı).
- (d) "Chapter I" yazısı: bu tur da beklenmiyor (renk hatası); çıkarsa yaz.
  **Sonuç (a):** çalıştı karekter hareket ediyo mekanik olarak ama yerinden kıpırdamıyo ilerlemiyo filan
  **Sonuç (b):** çalıştı
  **Sonuç (c):** anlamadım amk, oynarken tuş yok sayılır ne demek amk bana kendi terimlerini soyleme o ne amınakoyim ya, bi hata gormedim ama tek hata yazı çıkmadı hala
  **Sonuç (d):** yazı çıkmadı

### 4. Konuşma kutusu portresinin yeri — sahnede Numpad 6

Önceki bildirimin: "yazıların oldugu sağ tarafa taşıyor portre".
Ne değişti: portreye oyunun kendi ekranlarındaki gibi bir boyut verildi ve kutunun soluna, biraz küçültülerek kondu.
Beklenen:

- (a) Borcha'nın yüzü kutunun **solunda**; ad ve söz yazısının üstüne binmiyor.
- (b) Yüz çok küçük ya da çok büyük mü? ("iyi", "küçük", "büyük" yazman yeter.)
- (c) Düğmeler ve dallanma hâlâ çalışıyor (bozulmadı mı).
  **Sonuç (a):**çalışmadı: bu sefer ust uste binmiyo da çokkucuk kaldı yuz
  **Sonuç (b):**çok kucuk
  **Sonuç (c):**çalışıyo ama konusma kısmı taşıyor panelden

### 5. At üstünde koşma — at üstünde Alt

Önceki gözlemin: "atın ustunde harekete ederken alt a basınca stamina azalıyo da kosmamasına ragmen".
Ne değişti: koşma artık yalnız yayayken çalışıyor (oyunun "ata binmiş mi" bilgisiyle).
Beklenen:

- (a) At üstünde Alt basılıyken stamina çubuğu **azalmaz**.
- (b) Attan in, yaya Alt basılı yürü: hızlanırsın ve stamina azalır (bozulmadı mı).
  **Sonuç (a):** çalışıyor
  **Sonuç (b):** çalışıyor

### 6. "You have been seen" — tek adım (kasaba sokağı)

Geçen tur çok katmanlı olduğu için denenemedi; şehirde uyarının artık sürekli çıkmadığını gördün.
Beklenen:

- (a) Praven sokağında 1 dakika dolaş ve biriyle konuş: "You have been seen!" **hiç** çıkmıyor.
  **Sonuç (a):** çıkmıyor evet
  sonuç 2: duşman savaş şeyine girdim evet bu sefer dusman gorunce goruldun diyo ama bi sorun var dusman ai si beni biliyo savaş ortamında yani goruldun yazmasından çok once beni gorup ok atmaya filan başlıyo (ve ben daha çok şey istiyorumtestte ust orta kısımda hafif buyuk yazıyla  kırmızı"exposed",turuncu "searching" ,sarı "cautious"(yanlıs telaffuz etmis olabilirm), mavi "hidden" yazsın istiyom surekli olarak cunk ustealthi zaten bunun gibi stealthgrektiren şeylerde kullanıcam yani bu dil kuralı değil ama testi boyle yaz)
  (Düşmanla savaşta çıkıp çıkmadığı sonra, bir savaşa denk gelirsen tek satırla yazarsın; ayrı deneme açılmayacak.)

### 7. Esc — hangi ekranda duraklatma menüsü açılıyor (Praven sokağında)

Önceki bildirimin: "bi ekrandayken (öneğin hesap makinesi) escye basınca oyunun kendi duraklatma menusu geliyor".
Ne değişti: kod değişmedi. Geçen turdaki değişiklik bu ekranlara dokunmadı; ilk turda "çalıştı" dediğin denemeyle farkı
bulmak için aynı yerde üç ekranı ayrı ayrı soruyoruz. Her birinde ekranı aç, Esc'ye bir kez bas:

- (a) Telefon (Numpad 1): ekran kapandı mı, duraklatma menüsü açıldı mı, ikisi birden mi?
- (b) Hesap makinesi (K): aynı soru.
- (c) Excel (U): aynı soru.
  **Sonuç (a):** duraklama menusu açıldı oyunun kendi esc menusu ardından telefon kapandı ama sanırım oyun duraklama menusu açılınca gitti yani çunku eskiden de oyleydi
  **Sonuç (b):** duraklama menusu açıldı oyunun kendi esc menusu ardından telefon kapandı ama sanırım oyun duraklama menusu açılınca gitti yani çunku eskiden de oyleydi
  **Sonuç (c):** duraklama menusu açıldı oyunun kendi esc menusu ardından telefon kapandı ama sanırım oyun duraklama menusu açılınca gitti yani çunku eskiden de oyleydi

## Henüz düzelmeyenler (tekrar deneme gerekmez)

Hepsi yol haritasında; düzelince burada "tekrar dene" diye yeniden çıkacaklar.

1. Oyun Praven'de başlamıyor; stat/ad ekranı ve yüz editörü yine çıkıyor. Girdiğin ad ve yüz sonra koddakiyle eziliyor.
   **Neden henüz yok:** üç denemede bu iki ekran motorun kendi adımı çıktı; bir deney daha (A2) gerekiyor. Praven için
   bir aday düzeltme var (oyunun "şu anki kasaba" değerini Praven yapmak), o deneyle birlikte denenecek.
2. Karakter ekranında (C) ad yine değiştirilebiliyor (geçen tur da gördün). **Neden:** 1 ile aynı kök; birlikte çözülecek.
3. Haritada partiye **istediğin simgeyi** (ör. şehir simgesi ya da kalıcı bir kamp yeri) koymak. **Neden:** dilde bunun
   yolu var (`party.main_party.icon = map_icon.town`) ama derleyici bugün simge numarasını bozuyor (K-SİMGE). Kamp simgesi
   oyunun kendi kamp durumundan geçtiği için çalışıyor (geçen tur gördün).
4. Ekran renkleri: konuşma kutusunun ve hesap makinesinin arka planı mavimsi, sinematik "Chapter I" yazısı görünmüyor,
   hesap makinesinin görünüşü kötü. **Neden:** derleyici ekran kodundaki `#RRGGBB` rengini bozuyor (K-RENK; senin
   kodun doğru). Düzelince şunlar denenecek: (a) konuşma kutusu koyu gri, (b) hesap makinesi kahverengi-koyu,
   (c) sinematik yazısı beyaz ve görünür.
5. Hesap makinesinin düğmeleri ara sıra takılıyor. **Neden:** henüz bilinmiyor; renk düzelince tek bir denemeyle bakılacak.
6. **Değirmen yok (10.000 altınla da).** **Bu bir derleyici hatası, A0'da düzelecek:** UW değirmen bilgisini köyde
   oyunun **mal fiyatlarını** tuttuğu kutuya yazıyor; o kutu hiç boş olmadığı için oyun "bu köyde değirmen zaten var"
   sanıyor ve seçeneği gizliyor. Senin kodun doğru; para ile ilgisi yok. A0 bitince "tekrar dene" olarak gelecek.
7. **Ağaç vurulamıyor.** **Neden henüz bilinmiyor:** ya ağacın gövdesi kılıç darbesi almıyor (sınav kodunda başka bir
   gövde seçilir) ya da oyun sonradan doğan nesnelere can vermiyor. Deneme 2 hangisi olduğunu gösterecek.

---

<sub>Ajanlar için: 1. tur (13 deneme) ve 2. tur (9 deneme, 444e0b4) sahibinin doldurduğu sayfalar sözcüğü sözcüğüne
`docs/arsiv/checkup-2026-11.md` sonunda; deney gerçekleri `docs/KNOWLEDGE.md` [DENEY 2026-11-29b], [DENEY 2026-11-29c].
Bu tur (3. tur) → ROADMAP: 1 → A8 liste 10 (kamp `$auto_menu`); 2 → A8 "Ağaç vurulamıyor" [belirsiz] + liste 14; 3 → liste 11
(`no_dynamics` 1/0); 4 → liste 12 (portre boyutu); 5 → liste 13 (`agent.horse`); 6 → A5 (gizlilik); 7 → A8 "Esc" [belirsiz].
Henüz düzelmeyenler: 1–2 → A2/A8.7; 3 → K-SİMGE; 4 → K-RENK (+ "Chapter I" [belirsiz]); 5 → A8.6; 6 → K3 (A0); 7 → A8.2.
2. turda geçenler (tekrar sorulmuyor): kamp simgesi (a,b), dik ağaç, sinematik kamera ve tekrar basma, portre yüz/omuz,
bayraklar (a–c), dost selamı (a–d, A8.1 mikro kanıtlandı), kamp dinlenmesi, telefon/hesap makinesi açılıyor, yeni oyun.
Yeni deneme biçimi: numaralı başlık (ne ve hangi tuş) · "Önceki bildirimin" alıntısı · "Ne değişti" · "Beklenen:" alt
maddeler · boş "**Sonuç:**" satırları. Yeni hata biçimi: belirti · nasıl tekrarlanır · tahmin · önem.<br>
**Sınıflama (KARARNAMELER "Oyun bulgusu önce sınıflanır"; kanıt ROADMAP A2–A5, A8):** 1. tur: 1–2 [belirsiz] · 3 [mikro] ·
4 [makro K3; ilk mikro notu eksikti] · 5 [mikro] · 6 [mikro, 2. turda kanıtlandı] · 7 [belirsiz] · 8 (a) [makro K-RENK +
belirsiz] / (b, c) [mikro] · 9 portre [mikro], arka plan [makro K-RENK] · 10 kamp [mikro], "şehir simgesi" yolu [makro
K-SİMGE] · 11 görünüş [makro K-RENK], takılma [belirsiz]. 2. tur: kamp dönüşü [mikro] · no_dynamics [mikro] · portre yeri
[mikro] · atta koşma [mikro] · Esc [belirsiz] · ağaç vurulamıyor [belirsiz]. Listeler: ROADMAP A8 sonu.</sub>


## Sahibinin doldurduğu 4. deney turu (2026-11-29 gece)

Aşağısı `docs/CHECKUP.md`in sahibince doldurulmuş hâli, sözcüğü sözcüğüne (commit 73d563b sonrası).

# Oyunda denenecekler

**Bu sayfa soru sormuyor.** Burada senin oyunda deneyeceğin şeylerin listesi var. Her maddeyi dene, altındaki
**Sonuç:** satırına ne gördüğünü yaz. Bu kadar. Sonuçları bir sonraki oturum okuyup işler.

## Başlamadan önce

1. Warband launcher'ında **alex** modunu seç (29 Kasım gecesi 4. kez kuruldu).
2. **Yeni oyun** aç. Eski, önemli bir kaydını kullanma: bugünkü derleyicide kaydı bozabilen bilinen bir hata var
   (yol haritasının ilk kod durağı A0'da düzelecek; değirmen de bu hatadan, aşağıda).
3. Karakter yaratma ekranı ve yüz editörü yine çıkacak; bu biliniyor (aşağıda "Henüz düzelmeyenler" 1). Geç ve oyuna gir.
4. Bir tuş oyunun kendi kısayoluyla çakışırsa sonuç satırına "tuş çakıştı" yaz, yeter.
5. Bir madde birden çok soru soruyorsa (a), (b) diye ayrıldı: her birine ayrı cevap yaz. Deneyemediğine "denemedim" yaz.

## Denenecekler

Sonuç satırına örneğin şunu yaz: `çalıştı` ya da `çalışmadı: düğmeye basınca hiçbir şey olmadı`.
İstersen ekran görüntüsünün dosya adını da ekle.

**Not:** konuşma kutusunun ve hesap makinesinin arka plan rengi hâlâ bozuk ("Henüz düzelmeyenler" 4). Onlarda renge bakma.

### 1. Sinematik yazısı — sahnede Numpad 3

Önceki bildirimin: "bi hata gormedim ama tek hata yazı çıkmadı hala".
Ne değişti: "Chapter I - The Road to Praven" yazısı artık ekranın üstünde, dost/düşman sayısı ve stamina çubuğuyla aynı
yöntemle gösteriliyor (o yazıların rengi doğru çıkıyor).
Beklenen:

- (a) Numpad 3'e bas: kamera kayarken ekranın **üst ortasında**, beyaz ve biraz büyük "Chapter I - The Road to Praven" yazısı görünür.
- (b) Kamera normal hâline dönünce yazı kaybolur.
  **Sonuç (a):** çalışıyor: ama hala hidden ve stamina barı filan var yani bir sinematik gibi olmuyor ve koşmaya çalışınca stamina azalıyo adamın kontrolu hala olduğu için adam hareket etmese bile
  **Sonuç (b):** çalışıyor

### 2. Gizlilik durum yazısı — önce Praven sokağı, sonra bir savaş

Senin isteğin: "ust orta kısımda hafif buyuk yazıyla kırmızı "exposed", turuncu "searching", sarı "cautious", mavi "hidden" yazsın".
Ne değişti: bu dört yazı eklendi. Ne zaman hangisi çıkar:
kırmızı EXPOSED = bir düşman seni şu an görüyor · turuncu SEARCHING = düşman seni gözden kaybedeli 5 saniyeden az oldu ·
sarı CAUTIOUS = yakında (ayaktayken 50 m, çömelikken 16 m içinde) bir düşman var ama seni görmüyor · mavi HIDDEN = hiçbiri.
Beklenen:

- (a) Praven sokağında ekranın üst ortasında sürekli mavi **HIDDEN** yazar (kasabalılar düşman değil).
- (b) Bir savaşta (haydutlar ya da düşman lord) düşmana açıkta yaklaşınca yazı kırmızı **EXPOSED** olur.
- (c) Bir duvarın ya da evin arkasına saklanınca önce turuncu **SEARCHING**, 5 saniye sonra sarı **CAUTIOUS** ya da mavi **HIDDEN** olur.
  **Sonuç (a):** çalışıyor, ve bunu ozel kendi yaptıgımız gorev sahnesinde çalıştırmanın yolu yok mu abi ben şehirde dolanırken niye hidden desin ki, yani burda en az 2 makro soru var: 1- tanımladığımız ozellik spesifik yerlerde kullanılabiliyomu dilde, 2- kendim böyle sehirde gezme gibi bi gorev sahnesi oluşturabiliyo muyum (ornegin zindandan kaçma gardiyanlardan saklanmalı bi gorev sahnesi gibi?) ve bunu kullanabiliyomuyumoyun içinde?
  **Sonuç (b):** çalııyor
  **Sonuç (c):** çalışıyor da abi mantıksızlık var mikro hata, adam beni gormus expose olmusum niye hidden diyo ki adam once arar beni biraz sonra ben tamamen gizliysem cautious olur tetikte olur adamın yanından geçmişim gormus beni ancak uzun uzun sure sonra hidden der tekrar "bu adam gitti" diye dusunur ama mikro hata yani dilde sorun yok
  Bilgi (soru değil): düşmanın seni bu yazıdan önce görüp ok atması oyunun kendi yapay zekâsı; bu yazı bizim kendi
  "görüldün mü" hesabımız, oyunun askerlerinin gözünü değiştirmiyor. Askerlerin görmesini değiştirmek ayrı bir iş.

### 3. Ağaç vuruş sayısı — sahnede Numpad 7, ağaca kılıçla vur

Önceki bildirimin: "300 ready dedi ama ilk vruduğumda yine 300 kaldı dedi sonra azaldı".
Ne değişti: mesaj artık vuruşun gücünü düşüp kalanı yazıyor.
Beklenen:

- (a) İlk vuruşta "Tree hit for 25: 275 hit points left." gibi bir mesaj çıkar (sayılar vuruşa göre değişir; önemli olan
  ilk vuruşta kalanın 300'den az olması).
- (b) Can bitince ağaç devrilir ve "Timber! +5 wood (5 in all)." yazar.
  **Sonuç (a):** çalışıyor (en son hitten sonra - ye duşuyo canı ama devriliyo yani mikro sorun buyuk ihtimalle)
  **Sonuç (b):** çalışıyor
  Bilgi: ağaca yalnız belli açılardan vurulabiliyor, çünkü bu ağaç modelinde yalnız gövde vuruş alıyor (Numpad 8'deki hedef
  her yönden alıyor). Devrilince altının açık görünmesi de modelin kendisinden; ikisi sonraki turlarda.

### 4. Konuşma kutusu — sahnede Numpad 6

Önceki bildirimin: "çokkucuk kaldı yuz" ve "konusma kısmı taşıyor panelden".
Ne değişti: yüz büyütüldü; uzun ilk cümle iki satıra bölündü.
Beklenen:

- (a) Borcha'nın yüzü kutunun solunda, rahat görülecek büyüklükte; yazıların üstüne binmiyor.
- (b) İlk cümle iki satır: "You look like someone who could use a guide." / "Praven is dangerous at night." ve ikisi de kutunun içinde.
  **Sonuç (a):** çalışmıyor: hala çok kucuk 
  **Sonuç (b):** çalışıyor

### 5. Kamp menüsünün yazısı — dünya haritasında "Camp" → "Set up a camp here"

Önceki bildirimin: "night spent diyo ve night değil saat olması lazım".
Ne değişti: yazı artık "Rests taken in this camp: 0" (kaç kez dinlendiğini sayıyor).
Beklenen:

- (a) Menüde "Rests taken in this camp: 0" yazar; bir kez dinlenip menüye dönünce 1 olur.
  **Sonuç (a):** çalışıyor: ama 8 saat olmadan menuye dondu yani 1 olnuca dondu yani test için mi yaptın bilmiyorum

## Henüz düzelmeyenler (tekrar deneme gerekmez)

Hepsi yol haritasında; düzelince burada "tekrar dene" diye yeniden çıkacaklar.

1. Oyun Praven'de başlamıyor; stat/ad ekranı ve yüz editörü yine çıkıyor. Girdiğin ad ve yüz sonra koddakiyle eziliyor.
   **Neden henüz yok:** üç denemede bu iki ekran oyun motorunun kendi adımı çıktı; bir deney daha (A2) gerekiyor.
2. Karakter ekranında (C) ad yine değiştirilebiliyor. **Neden:** 1 ile aynı kök; birlikte çözülecek.
3. Haritada partiye **istediğin simgeyi** (ör. şehir simgesi) koymak. **Neden: derleyici hatası** — dilde yolu var ama
   derleyici bugün simge numarasını bozuyor. Kamp simgesi başka yoldan geçtiği için çalışıyor.
4. Konuşma kutusu ve hesap makinesinin arka planı mavimsi; hesap makinesi kötü görünüyor. **Neden: derleyici hatası** —
   ekran kodundaki renk sayısını bozuyor (senin kodun doğru). Düzelince "tekrar dene" gelecek.
5. Hesap makinesinin düğmeleri ara sıra takılıyor. **Neden:** henüz bilinmiyor; renk düzelince bakılacak.
6. **Değirmen yok (10.000 altınla da).** **Neden: derleyici hatası, A0'da düzelecek** — değirmen bilgisi köyde oyunun mal
   fiyatlarını tuttuğu yere yazılıyor; orası hiç boş olmadığı için oyun "değirmen zaten var" sanıyor. Para ile ilgisi yok.
7. **Ekran açıkken Esc oyunun duraklatma menüsünü de açıyor** (telefon, hesap makinesi, Excel; sen de "eskiden de öyleydi"
   dedin). **Neden:** derleyici hatası değil; oyun motoru Esc'yi bu yöntemle yakalasak da kendi menüsünü açıyor. Başka
   modların bunu nasıl çözdüğüne bakılacak; çözüm yoksa "oyunun sınırı" diye yazılacak.
8. **Yoldaşlarla gezilebilen kamp** (senin asıl kamp isteğin). **Neden:** yeni bir sınav; önce oyunun kendi kamp sahnesi ve
   yoldaşları sahneye koyma yolu tasarlanacak, sonra yazılacak.
9. Kamp menüsünden yeniden dinlenince parti haritada tıkladığın yere birkaç adım yürüyor. **Neden:** henüz bilinmiyor
   (tıkladığın yer partinin hedefi olarak kalıyor olabilir).
10. Ağaç yalnız belli açılardan vuruluyor ve devrilince altı açık görünüyor. **Neden:** seçtiğimiz ağaç modelinin
    kendisi; başka bir model ya da devrilince oyunun kendi devrik ağacına geçmek denenecek.

---

<sub>Ajanlar için: 1.–3. turların sahibince doldurulmuş sayfaları sözcüğü sözcüğüne `docs/arsiv/checkup-2026-11.md` sonunda;
deney gerçekleri `docs/KNOWLEDGE.md` [DENEY 2026-11-29b/c/d]. Bu tur (4. tur) → ROADMAP A8 liste: 1 → 17; 2 → 19; 3 → 16;
4 → 18; 5 → 15. Henüz düzelmeyenler: 1–2 → A2/A8.7; 3 → K-SİMGE; 4 → K-RENK; 5 → A8.6; 6 → K3 (A0); 7 → A8 "Esc = motor
davranışı"; 8–9 → A8 "Sınav istekleri"; 10 → A8 ağaç maddesi. 3. turda geçenler (tekrar sorulmuyor): kamp menüsüne dönüş
(a–d), sinematikte donma ve sonra yürüme, atta koşma yok, şehirde gizlilik uyarısı yok, ağaçta "Tree ready" ve vuruş algısı,
Numpad 8 hedefi. Biçim: numaralı başlık (ne ve hangi tuş) · "Önceki bildirimin" alıntısı · "Ne değişti" · "Beklenen:" alt
maddeler · boş "**Sonuç:**" satırları. **Yalnız tuş ve ekranda görüneni yaz; ajan terimi kullanma (sahibinin 3. tur
uyarısı); deneme mümkünse tek adım.** Yeni hata biçimi: belirti · nasıl tekrarlanır · tahmin · önem.<br>
**Sınıflama (KARARNAMELER "Oyun bulgusu önce sınıflanır"; kanıt ROADMAP A2–A5, A8):** 1. tur: 1–2 [belirsiz] · 3 [mikro] ·
4 [makro K3] · 5 [mikro] · 6 [mikro, kanıtlandı] · 7 [mikro, 3. turda çözüldü: açı/gövde] · 8 (a) [belirsiz] / (b, c) [mikro,
kanıtlandı] · 9 portre [mikro], arka plan [makro K-RENK] · 10 kamp [mikro], "şehir simgesi" yolu [makro K-SİMGE] ·
11 görünüş [makro K-RENK], takılma [belirsiz]. 2. tur: kamp dönüşü [mikro, kanıtlandı] · no_dynamics [mikro, kanıtlandı] ·
portre [mikro] · atta koşma [mikro, kanıtlandı] · Esc [motor davranışı, 3. tur] · ağaç [mikro]. 3. tur: kamp yazısı [mikro] ·
vuruş mesajı [mikro] + K-OLAY-PARAM [kolaylık] · "Chapter I" [belirsiz] · portre/taşma [mikro] · gizlilik yazısı [sınav isteği] ·
gezilebilen kamp [yeni sınav] · dinlenmede yürüme [belirsiz].</sub>

## Sahibinin doldurduğu 5. deney turu (2026-11-29 akşam), sözcüğü sözcüğüne

> İşlendi: KNOWLEDGE [DENEY 2026-11-29f]; K-RENK ve K-SİMGE oyunda doğrulandı (ROADMAP A8).

## Denenecekler

Sonuç satırına örneğin şunu yaz: `çalıştı` ya da `çalışmadı: düğmeye basınca hiçbir şey olmadı`.
İstersen ekran görüntüsünün dosya adını da ekle.

### 1. Sinematik sırasında ekran temiz — sahnede Numpad 3

Önceki bildirimin: "hala hidden ve stamina barı filan var yani bir sinematik gibi olmuyor ve koşmaya çalışınca stamina azalıyo".
Ne değişti: kamera kayarken ekrandaki stamina çubuğu, dost/düşman sayısı ve gizlilik yazısı gizleniyor; Alt ile koşma kapalı.
Beklenen:

- (a) Kamera kayarken ekranda yalnız "Chapter I - The Road to Praven" yazısı var; stamina çubuğu ve dost/düşman sayısı yok.
- (b) Kamera kayarken Alt'a basılı tut: stamina azalmıyor.
- (c) Kamera normale dönünce stamina çubuğu ve dost/düşman sayısı geri geliyor.
  **Sonuç (a):** çalışıyor
  **Sonuç (b):** çalışıyor
  **Sonuç (c):** çalışıyor

### 2. Gizlilik yazısının sırası — önce Praven sokağı, sonra bir savaş

Önceki bildirimin: "şehirde dolanırken niye hidden desin ki" ve "adam beni gormus expose olmusum niye hidden diyo ki adam
once arar beni biraz sonra ben tamamen gizliysem cautious olur ... ancak uzun uzun sure sonra hidden der".
Ne değişti: yazı yalnız sahnede düşman varken çıkıyor. Sıra artık senin dediğin gibi: kırmızı EXPOSED (görüyor) → seni
kaybedince 10 saniye turuncu SEARCHING → sonra 40. saniyeye kadar sarı CAUTIOUS → ancak ondan sonra mavi HIDDEN.
Beklenen:

- (a) Praven sokağında üst ortada **hiçbir** gizlilik yazısı yok.
- (b) Savaşta düşman seni görünce kırmızı EXPOSED.
- (c) Saklanınca: önce turuncu SEARCHING (yaklaşık 10 sn), sonra sarı CAUTIOUS (yaklaşık 30 sn daha), en sonda mavi HIDDEN.
  **Sonuç (a):** çalışıyor
  **Sonuç (b):** çalışıyor
  **Sonuç (c):** çalışıyor

### 3. Konuşma kutusunda yüz büyüklüğü — sahnede Numpad 6

Önceki bildirimin: "hala çok kucuk".
Ne değişti: yüz oyunun kendi ekranlarındaki büyüklüğe yakın büyütüldü; yazılar ve düğmeler biraz sağa kaydı.
Beklenen:

- (a) Yüz rahatça görülüyor ("iyi", "hâlâ küçük" ya da "büyük" yaz).
- (b) Yüz, ad ve konuşma yazısının üstüne binmiyor; yazılar ve iki düğme kutunun içinde.
  **Sonuç (a):** hala küçük ama bi oncekine göre biraz daha buuyk
  **Sonuç (b):** çalışıyor

### 4. Ağaç mesajında eksi sayı — sahnede Numpad 7, ağacı kesene kadar vur

Önceki bildirimin: "en son hitten sonra - ye duşuyo canı ama devriliyo".
Ne değişti: kalan can mesajda 0'ın altına inmiyor.
Beklenen:

- (a) Son vuruşta "… 0 hit points left." yazar (eksi sayı yok), ağaç devrilir, "Timber! +5 wood" yazar.
  **Sonuç (a):** çalışıyor

## Derleyici düzeltmesi gelince denenecekler (şimdi deneme)

Başka bir oturum şu an iki derleyici hatasını (renk ve harita simgesi) düzeltiyor. Bu sayfanın en üstüne "derleyici
düzeltmesi kuruldu" diye bir not eklenince bu üç maddeyi dene; o not yoksa atla.

### 5. Ekran renkleri

- (a) Numpad 6 konuşma kutusunun arka planı **koyu gri** (mavimsi değil).
- (b) K hesap makinesinin arka planı **koyu kahverengi** (mavimsi değil).
  **Sonuç (a):** çalışıyor
  **Sonuç (b):** çalışıyor

### 6. Sinematik yazısının eski yolu

- (a) Numpad 3'te "Chapter I" yazısı bu turda zaten çıkıyor olmalı (1. madde); renk düzeltmesinden sonra da çıkıyor ve beyaz mı?
  **Sonuç (a):** çalışıyor

### 7. Haritada şehir simgesi — senin ölçün: "istersek oraya şehir simgesi bile koyabilmeliyiz"

Dünya haritasında "Camp" menüsünü aç. İki yeni deneme seçeneği var:

- (a) "Test: show my party as a town on the map" seç: haritada senin partin **şehir simgesiyle** görünür.
- (b) Haritada biraz yürü: simge şehir olarak kalıyor mu?
- (c) "Camp" → "Test: show my party normally again": simge yine adam/atlı olur.
  **Sonuç (a):** çalışıyor
  **Sonuç (b):** çalışıyor
  **Sonuç (c):** çalışıyor

