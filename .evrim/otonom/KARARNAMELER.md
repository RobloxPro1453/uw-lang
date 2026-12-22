# Kararnameler (otonom ofis öz-ayar ve sistem kuralları)

Bu dosya, otonom yazılım ofisinin kendi kendine aldığı tempo ayarlarını, pencere verimlilik hükümlerini ve ajanların açık çerçeveyle (`ACIK_CERCEVE`) yazdığı kalıcı sistem kurallarını saklar. Sahibi tarafından kısıtlanmadıkça ofis her pencerede yöntemini, şerit sayısını, araç düzenini ve çalışma biçimini buradaki kararlarla geliştirir.

<!-- Biçim:
## [tarih saat] [tempo|strateji|arac|verimlilik] Kısa başlık
- **Bulgu:** Ne gözlemlendi (ör. pencere %30 kullanımda kapandı / 2 çevrimde commit yok / araç eksikliği).
- **Karar:** Ne değiştirildi (ör. paceBand 8->6, şerit 3->4, strateji değişimi, yeni yardımcı kural).
- **Beklenen etki:** ...
-->

## ETKİN ÖZET

Aşağıdaki kararnamelerin şu an geçerli çekirdeği (ayrıntı ve gerekçe ilgili başlıkta; yerini alanlar başlıklarında işaretli):
- **Tempo (2026-12-22, sahibi):** tur bir kırıntı değil bir cephedir; aşağıdaki "Cephe düzeni".
- **Kota freni (2026-12-05):** tek fren 5 saatlik plan limiti (`get_usage`, ~%90); `cv guard` haftalık/kalibre uyarıları işi durdurmaz.
- **Verim döngüsü (2026-12-06):** her iş turu sonunda `python py/verim.py kaydet …`; `ANALIZ_ZAMANI` (4 tur) ise aynı turda `analiz`; en verimli yöntem varsayılan.
- **Tur verimi (2026-12-05):** limit = yük; bağlam ~250k'yı geçince devir notu yazıp oturum değiştir.
- **Madde ya kapanır ya bölünür (2026-12-05):** tur sonunda `[x]` ya da yapılan kısım `[x]` + kalan `<ID>k` maddesi; "Kısmen" açık madde yasak.
- **Belge yaşam döngüsü (2026-11-22):** tek giriş `docs/HARITA.md`; haritasız/diskte olmayan belge `cargo test`'i kırar; canlı/başvuru/arşiv üç katman.
- **Hiçbir şey silinmez (2026-11-29):** eskiyen `docs/arsiv/`'e nedeniyle taşınır, kaydı `docs/arsiv/README.md` sicilinde.
- **Kelimeler oyundan gelir (2026-11-22):** motor kelimeleri `kit-meta/easy/ops.json`'dan; derleyiciye mekanik kelime eklenmez.
- **Ad uydurma yasağı (2026-11-15):** Native'e ait her ad kitten/atlas'tan alınır; uydurma örnek açıkça işaretlenir.
- **Önce dikey dilim (2026-11-14):** yeni özellik, onu kullanan örnek + altın test olmadan eklenmez.
- **Native belleği ölçülür (2026-11-29, A0):** tahmin edilmez; **mikro/makro (2026-11-29):** oyun bulgusu önce sınıflanır.
- **DIL_V1 donmuş (2026-11-29):** `docs/meclis/v2/DIL_V1.md`; mimariyi değiştiren karar meclis olmadan alınmaz.
- **MS eşitlik kapısı (2026-12-05):** ROADMAP O0.1–O0.5 geçmeden v1 ilan edilmez; **motor sınırı** ancak 3+ dolambaçlı yol kanıtla denenince yazılır.
- **Hibrit test & derleme (2026-12-15):** Hafif/hedefli testler (`cargo check`, tek paket, `tsc --noEmit`, `docs_map`) yerelde; ağır tam kapı (`cargo test --workspace`, `uw coverage`, release `.exe` derlemeleri) **GitHub Actions bulutunda** koşulur (yerel PC'yi yakmama kuralı; `AGENTS.md`).
- **CodeRabbit (2026-12-15 güncelleme):** Advanced bitti (≤150 dosya, 3 saat pencere); artık her turda değil **yalnız kritik/yüksek riskli dönemeçlerde** ve `--dir` ile daraltılarak kullanılır (`AGENTS.md`).
- **Harita Editörü 2.0 vizyonu (2026-12-15):** Pasif harita değil, mekansal katman → saf UW kod köprüsü (poligon/bölge, devriye rotası, çember, 3B `map.txt`; derleyiciye mekanik kelime eklemeden saf geometri verisi + `std.geo`). Şimdilik not alındı, derin tasarım sonra.
- **İş bölümü + tek tezgâh (2026-12-14):** ince/karmaşık iş Claude+Antigravity'de, hacimli inşaat bu hatta; her şey UW Studio platformu altında, mevcut tasarım dili bozulmadan; dokunulan her şey anında DEVIR/PROGRESS'e (devirde mal kalmasın).

## Etkin kararnameler

## [2026-12-22] [tempo] Cephe düzeni: büyük işler aynı anda, eksikler toptan (sahibi kararı)
- **Bulgu:** Sahibi: "çok ince işlerle boğuluyoruz". Tek yürütücü sırayla küçük düzeltme yapıyor, vaktin çoğu derleme ve test beklemeye gidiyordu.
- **Karar:** (1) Tur, modcunun yeni yapabileceği 3-4 büyük cepheye bölünür; her cephe kendi worktree'sinde bir Opus ajanına, dosya sahipliği ayrık verilir. (2) Eksikler tek tek aranmaz: `opencode-go/deepseek-v4.1-flash` (fast değil) 8 yazar yalnız `docs/guide.md` ile gerçek mod yazar, takıldıkları `LOG.md`'den toplanıp kök nedene göre bir pakette düzeltilir. (3) Ana oturum böler, denetler, birleştirir; test ve yayın birleşmiş paket için bir kez. (4) Bulut sonucu beklenmez, sıradaki işte bakılır. (5) Dört Opus'un açılışı 5 saatlik pencereden ~25 puan yedi, sonra yavaşladı: ajanlara sık commit söylenir, `get_usage` izlenir.
- **Beklenen etki:** Aynı kaliteyle, tur başına kapanan iş birkaç katı; ölçüsü `py/verim.py`.

## [2026-12-15] [arac] Hibrit test & derleme düzeni: hafif yerelde, ağır GitHub Actions bulutunda (sahibi kararı)
- **Bulgu:** Yerel PC eski ve 2.300+ testlik `cargo test --workspace`, `uw coverage` ve release `.exe` / Tauri derlemelerinde aşırı ısınıp zorlanıyor; buna karşın yerel ajanlı geliştirme (Antigravity, Claude, OpenCode) konforlu.
- **Karar:** (1) Geliştirme ve hafif/hedefli doğrulama (Katman 1–2: `cargo check`, tek dosya/paket testi, `docs_map`, `tsc --noEmit`) **yerel PC'de** sürer. (2) Ağır tam kapı işleri (Katman 3: `cargo test --workspace`, `uw coverage`, `uw.exe` / `uw-studio.exe` release derlemeleri) **GitHub Actions** bulutuna taşınır (public repoda standart Linux/Windows runner'lar ücretsiz ve sınırsız; private geliştirme aynasında GitHub Pro ile aylık ~3.000 dk Linux). (3) Ajanlar yerel PC'de gereksiz yere tam `cargo test --workspace` veya tekrarlı `--release` derlemesi koşturmaz; buluttan dönen adım/hata loglarını (`gh run view --log-failed` veya GitHub Actions API) okuyarak teşhis koyar. (4) İç belgeler (`.evrim/`, `docs/meclis/`) public repoya asla gitmez; public Actions yalnız filtreli açık kaynak ağacında çalışır. `AGENTS.md` güncellendi.
- **Beklenen etki:** Yerel PC serin ve hızlı kalır, ajan konforu korunur, tam test ve Windows `.exe` derlemeleri bedava bulut makinelerinde daha hızlı ve temiz loglarla biter.

## [2026-12-15] [arac] CodeRabbit CLI sıkı kota kuralı (Advanced bitti — sahibi kararı)
- **Bulgu:** CodeRabbit Advanced üyeliği sona erdi; yeni sınırlar **en çok 150 dosya** ve **3 saatlik pencere**. Eski "her kod turunda otomatik çalıştır" kuralı kotayı anında tüketir.
- **Karar:** (1) CodeRabbit artık her turda otomatik koşulmaz; yalnız **kritik/yüksek riskli noktalarda** (çekirdek bellek/kayıt güvenliği, büyük birleştirme/refactor, durak kapanışı, release öncesi) çalıştırılır. (2) Her koşuda değişen dosya sayısı 150 altında tutulur, gerekirse `--dir` ile yalnızca kritik klasör taranır. (3) Küçük düzeltmeler, UI cilası ve rutin turlar yerel testlerle (`cargo test`) kapanır. `AGENTS.md` buna göre güncellendi.
- **Beklenen etki:** Sınırlı CodeRabbit hakkı gerçekten gizli mantık/veri kaybı riski taşıyan kritik noktalara saklanır.

## [2026-12-15] [strateji] Harita Editörü 2.0 ("Hidden Gem" — Mekansal Katman → Saf UW Kod Köprüsü, sahibi vizyonu)
- **Bulgu:** Harita Editörü şu an sadece 1400px 2B PNG + tekil parti taşıma ekranı; modcu için "aa ne güzel harita" izleme alanının ötesine geçmiyor ve iki bug taşıyor (`coordsOf` ÷1000 ve 25 `{!}` kuklası).
- **Karar (tasarım notu — henüz uygulanmayacak, ileride derinlemesine tasarlanacak):** Harita Editörü pasif görüntüleyici olmaktan çıkarılıp **kodla canlı bağlı mekansal tasarım tezgâhına** dönüştürülecek. Perspektif Anayasası korunur: derleyiciye asla `haydutzone` veya `patrol` gibi oyun mekaniği kelimesi eklenmez; bunun yerine Harita Editörü haritada çizilen **saf geometri katmanlarını** (adlandırılmış poligonlar/bölgeler, çoklu-nokta rotaları/koridorlar, çember/yarıçaplar, referans noktaları) proje içine **saf UW veri/sabit dosyası** olarak üretir ve modcu normal UW kodunda (`std.geo` / `contains(pos)`, `random_point()`, `waypoints()`, mesafe/bölge denetimi) bunu istediğini yapmak için kullanır (ör. Suno yakınında `haydutzone` poligonu çizip içinde nehir korsanı spawn çarpanını 10x yapmak, deniz yağmacısı devriyesi gezdirmek, pusu/gümrük/krallık sınır alanı, kervan ticaret koridorları, canlı `uw sim` yoğunluk ısı haritası, 3B WebGL `map.txt` arazi/biyom düzenleme, tek tık Native şehir override & yeni yerleşim ekleme).
- **Beklenen etki:** Warband modlamasında kimsenin elinde olmayan, elle `(x, y)` koordinatı ezberlemeyi bitiren amiral gemisi bir Studio yeteneği.

## [2026-12-14] [strateji] İş bölümü + UW Studio tek-tezgâh platformu (sahibi kararı)
- **Bulgu:** Beyin fırtınası (2026-12-14 gece): küçük araçlar/tool'lar yetmiyor; kullanıcı (standart modcu) her şeyi tek yerde istiyor ve iş, ince compiler işçiliği ile hacimli inşaat arasında bölünebiliyor.
- **Karar:** (1) **İş bölümü:** ince/karmaşık işler (compiler çekirdek mantığı, zor bug'lar, optimizasyon, mimari) Claude + Antigravity'ye; hacimli mekanik inşaat (yeni paneller/araçlar, veri/test/belge tamamlama) bu hatta. Karmaşık bir şeye takılan iş park edilir + gerekçesi DEVIR'a yazılır, yolda tıkanılmaz. (2) **Tek tezgâh:** her şey UW Studio altında toplanır — Studio bir işletim sistemi gibi; programlar/paneller ona kurulur (editör, tablo editörü, character studio, diyalog grafı, harita/sahne editörü, sim hata ayıklayıcı, watch+oyna, asset denetimi, referanslar, paketleme, akademi). Ayrı repo ürünü değil, hepsi Studio çatısı. (3) **Tasarım güvenliği (bağlayıcı):** var olan Studio tasarım temasını/dilini bozma; yeni tasarım uydurma, her panel mevcut dilde, "safe oyna" — tasarım önemli. (4) **Devir disiplini:** geliştirme sırasında dokunulan her şey anında DEVIR/PROGRESS'e yazılır (sahibi özellikle hatırlattı: proje Claude'a devredilince mal kalmasın). (5) Bu karar sonrası inşaata **sahibin compact sonrası hücum emriyle** başlanır; emir gelmeden yeni inşaata girilmez.
- **Not:** Karar anında beleş API 2026-12-14 24:00'te bitiyordu; hacim planı (ölçüm → altın/veri fabrikaları + Studio panelleri) o pencereye göre kuruldu, iş bölümü kalıcıdır.

## [2026-12-06] [verimlilik] Verim döngüsü: ölç, karşılaştır, yöntem dene (sahibi: "evrim yok ortada")
- **Bulgu:** `cv round` çıktıyı kod satırıyla ölçüyor (bu projede asıl çıktı kapanan madde, oyunda kanıt, bulunan hata); tur 19 bir gün açık kaldı; GUNLUK "Değdi: evet" hep evet; hangi yöntemin denendiği yazılmıyordu → "ne yapınca verim artıyor" cevapsızdı.
- **Karar:** (1) Her iş turu sonunda `python py/verim.py kaydet --kota5s <5s puanı> --yontem <etiketler> --kapanan N --deney N --hata N --test N [--belge N]` (kota5s = `get_usage` 5 saatlik yüzde farkı, ölçülmüş). (2) `py/verim.py durum` `ANALIZ_ZAMANI` derse (4 tur) **aynı turda** `py/verim.py analiz` → `.evrim/otonom/VERIM.md`; en verimli yöntem varsayılan olur, hiç denenmeyenlerden **biri** sonraki 4 turda denenir; yeni yöntem icat edilirse `METHODS`'a eklenir. (3) Ağırlıklar ve yöntemler de hipotezdir: analiz değiştirebilir, gerekçe `cv lesson`. (4) Hedef: aynı işin kota maliyeti tur tur düşsün (örn. %40 → %10); düşmüyorsa analiz nedenini yazar.
- **İlk ölçüm (2026-12-06, 4 tahmini tur):** probe-dongusu 0,94 puan/kota-puanı; alt-ajan-serit 0,72; tek-akis 0,25; alt-ajan-denetim 0,27.

## [2026-11-14] [strateji] Derleyici kitin üstüne oturur, onu değiştirmez
- **Bulgu:** Module System 1.171'in `process_*.py` zinciri yıllardır test edilmiş; Python 2.7 ile çalışıyor.
- **Karar:** Derleyici ~~Python 3~~ **Rust** ile yazılır (bkz. aşağıdaki Rust kararnamesi) ve yalnız `module_*.py` üretir; build kitin kendi Python 2.7'siyle yapılır. Kit dosyaları depoya girmez (TaleWorlds kodu, açık kaynak depo); yol `uw.toml`'dan okunur.
- **Beklenen etki:** Oyunu bozma riski düşük, üretilen kod okunabilir, depo yayımlanabilir.

## [2026-11-14] [strateji] Kit bilgisi elle değil, betikle çıkarılır
- **Karar:** Operasyon tablosu, kanca listesi, aralık sabitleri ve hardwired kayıtlar kitten bir betikle okunur ve tablo olarak üretilir; hiçbir ajan bu bilgiyi ezberden ya da elle kopyalamaz.
- **Beklenen etki:** ~900 operasyonda yazım hatası sıfır, kit sürümü değişince tablo yeniden üretilir.

## [2026-11-14] [strateji] Önce dikey dilim, sonra genişlik
- **Karar:** Faz 1'de dilin her özelliği değil, `examples/praven_start`'ı uçtan uca geçiren en ince yol yapılır. Yeni özellik, onu kullanan bir örnek + altın test olmadan eklenmez.
- **Beklenen etki:** Her turda çalışan bir şey kalır; büyük ama yarım derleyici riski yok.

## [2026-11-14] [arac] Doğrulama = altın test + kit build'i
- **Karar:** Her derleyici değişikliğinden sonra: birim/altın testler (`.uw` → beklenen `module_*.py`) ve örneklerin kit build'i (`Modules/universalwarband/`'a, hatasız). Oyunu açmak **nihai** doğrulama değildir: küçük sessiz hata oyunda görünmez. Ama sahibi 2026-11-15'te netleştirdi: oyuna girip bakmak küçük şeyler için tamamlayıcı doğrulama sayılır. Faz 0 oyun sondaları (D4 başlangıç akışı, D5 Türkçe, D6 birimler, D7 log) onaylandı; ayrı test modu klasöründe yapılır, sonuç `docs/KNOWLEDGE.md`'ye.

## [2026-11-14] [strateji] Hazır kod önce
- **Karar:** Her yeni alt sistemden önce 10 dakikalık "hazırı var mı" taraması; MIT/Apache/BSD/ISC ise lisans başlığı korunarak kullanılır. Lisansı belirsiz kod yalnız fikir için okunur, kopyalanmaz.

## [2026-11-14] [strateji] Derleyici Rust ile, küçük crate'ler halinde
- **Bulgu:** Sahibinin korkusu: kod büyüyünce bir hatayı düzeltirken başkası çıkıyor, kontrol kayboluyor. Derleyici; çok sayıda AST/IR durumu olan, tip hatasına açık bir program.
- **Karar:** Rust (sistemde cargo 1.99 kurulu). Gerekçe: (1) `enum` + eksiksiz `match`: yeni bir dil yapısı eklenip bir yerde ele alınmazsa derleme durur — unutma hatası test beklemeden yakalanır; (2) ucuz modelin (DeepSeek) yanlışını derleyici anında söyler, döngü hızlanır; (3) modculara tek `uw.exe` dağıtılır, Python 3 kurdurmayız; (4) ekosistem hazır: `rowan` (kayıpsız sözdizimi ağacı), `logos` (lexer), `insta` (altın testler), `ariadne`/`codespan` (güzel hata mesajı), `tower-lsp` (editör) — hepsi MIT/Apache.
- **Önlem:** Ödünç denetleyiciyle (borrow checker) boğuşmamak için basit stil: veri bir "arena"da, referans yerine sayısal kimlik (`ItemId`), gerektiğinde `clone`. `unsafe` yasak.
- **Geri dönüş koşulu:** Faz 1'in ilk iki haftasında ucuz model Rust'ta tekrar tekrar takılıyorsa (aynı derleme hatası 3+ tur) Meclis toplanır.
> Not (2026-11-29): Gerekçe (2) ve geri dönüş koşulundaki ucuz model/DeepSeek ve "Faz 1" ifadeleri geçersiz; 2026-11-28'den beri kodu Claude yazar, Faz yerine ROADMAP durakları (S → A0 → A → …) geçerli. Rust kararı kendisi geçerli.

## [2026-11-14] [strateji] Parçalı mimari: crate başına sözleşme
- **Karar:** Her crate'in kökünde kısa `README.md`: tek işi, girdisi, çıktısı, kimlere bağımlı. Ajan bir iş için yalnız ilgili crate(ler)i okur. Crate'ler arası bağımlılık tek yönlü (diag en dipte; syntax → check → lower → plan → emit → kitrun → verify; atlas veri sağlar; cli en üstte — meclis 2026-11-15); döngü yasak.
- **Beklenen etki:** Token tasarrufu, yerel hata, kontrol kaybı yok.

## [2026-11-14] [strateji] Tasarım ilkeleri (her yeni dil özelliği bunlardan geçer)
1. **Bir şey = bir dosya/blok.** Eklemek dosya eklemek, kaldırmak dosya silmek.
2. **Sessiz bozulma yok.** Kaldırılan/yanlış yazılan şeye referans kalırsa derleyici satır ve öneriyle durur.
3. **Mekanik tek blokta; dağıtmak dokuyucunun işi** (`feature`, `ability`, `resource` → çok dosya).
4. **Kayıpsız sözdizimi:** her `.uw` araçla bozulmadan yeniden yazılabilir (biçimlendirici, GUI, şablon).
5. **Önce Native'i anlamak:** Native verisi kitin kendi Python 2.7'siyle yüklenip JSON'a dökülür; ezber ve elle kopya yok.
6. **Derleme yan etkisiz:** dosya yaratma/şablon işi `uw new` aracında, dilde değil.
7. **Hata mesajı önce Türkçe**, kodlu (`E0001`), katalogdan; metin koda gömülmez.

## [2026-11-14] [strateji] Çekirdek ilkel verir, mekanik vermez
- **Bulgu:** Sahibi açıkça düzeltti: "Bunları built-in fonksiyon yapma, kolayca oluşturabilecek altyapıyı sağla." Önceki taslakta `resource`/`ability` gibi hazır mekanik blokları çekirdeğe konmuştu.
- **Karar:** Çekirdeğe yalnız genel ilkeller girer: zaman içinde akan kod (`wait`, derleyici durum makinesine çevirir), alanlar (otomatik slot), olaylar (motor kancaları + kullanıcı olayları), seçicili enjeksiyon, bildirimsel UI + değer bağlama, kamera/efekt, etkileşimli sahne nesnesi, varlık hattı, `raw:` kaçış kapısı. Somut mekanikler (sprint, enerji, gizlilik…) yalnız örnek paket ya da test olarak yazılır, çekirdekte özel durum olarak kodlanmaz.
- **Test:** Yeni bir çekirdek özelliği önerilince sor: "Bu bir mekanik mi, yoksa birçok mekaniği mümkün kılan bir yapı taşı mı?" Mekanikse çekirdeğe girmez.

## [2026-11-14] [strateji] Pilot mod çerçevenin kabul testidir
- **Karar:** Her fazın kabulünde sahibinin pilot modundan (köy → savaş → intikam yolculuğu) bir sahne UW ile yazılıp derlenir (`examples/pilot/`). Sahne yazılırken "burada Native'e kaçmak zorunda kaldım" denen her yer çekirdekte eksik bir ilkel adayıdır → ROADMAP'e yazılır.

## [2026-11-15] [strateji] Evrensellik garantisi: UW ⊇ Module System
- **Bulgu:** Sahibi üç kez aynı şeyi vurguladı: UW bir modun tasarımına karar vermez; Module System'de mümkün olan her şey UW'de de mümkün ve daha kolay olmalı.
- **Karar:** Kat 0 = kitteki bütün operasyonlar isimli/tipli fonksiyon olarak (tablo kitten otomatik). Faz 1'in kabulüne eklenir: operasyon tablosundaki her operasyon UW'den çağrılabiliyor (otomatik test, tablo üzerinde döner). Üst katlar alttakini kapatmaz; `raw:` her yerde kullanılabilir.
- **Test:** "Bu özellik modcunun yapabileceği bir şeyi kısıtlıyor mu?" Kısıtlıyorsa reddedilir ya da bir kat aşağı inme yolu eklenir.

## [2026-11-15] [strateji] Mimari, büyük meclis kararı olmadan kesinleşmez
- **Bulgu:** Sahibi: "Bu bir çevirici değil; dosyaların bağları ve etkileşimi çok büyük." Şu anki ARCHITECTURE tek kişinin taslağı.
- **Karar:** Bir sonraki 5 saatlik pencere büyük meclise ayrılır (sahibinin onayıyla tamamını kullanabilir). Girdi: `docs/arsiv/MECLIS_GUNDEMI.md`. Meclisten önce kod yazılmaz; meclisten sonra ARCHITECTURE "taslak" etiketini kaybeder.
- **Not:** `docs/arsiv/MECLIS_GUNDEMI.md` belge diyetinin bilinçli istisnasıdır (sahibi bilginin birikmesini istedi); meclis bitince kapanır.
- **Sonuç (2026-11-15):** Meclis toplandı (1 Opus, 2 Sonnet, 3 Haiku); karar `docs/arsiv/meclis-yon1-yon2/KARAR.md`, ARCHITECTURE yeniden yazıldı. Kod yasağı kalktı; ilk iş Faz 0 deneyleri (D1 → D2 → D4).

## [2026-11-15] [strateji] Meclis kuralları: Native + fark
- **Bulgu:** Kitin bütün `process_*.py` dosyaları modülleri yalnız değer olarak (`from module_X import *`) alıyor; modül metnini okuyan tek dosya çağrılmayan `process_line_correction.py` (docs/arsiv/meclis-yon1-yon2/kanit-H1.md, KARAR.md).
- **Karar (kalıcı kurallar):**
  1. Native `module_*.py` metni kesilmez ya da yeniden basılmaz, Native Python nesneleri yerinde değiştirilmez; değişiklik sarmalayıcıda, derin kopya üstünde, adla (`ad#n`) ya da kararlı anahtarla bulunan girdide yapılır; hedef yoksa ya da belirsizse derleme durur.
  2. Faz 1'de ID taşıyan tablolarda Native girdisi silinmez, yer değiştirmez; yalnız gövde değişir, yeni girdi sona eklenir. Adsız sıralı tablolarda (diyalog, trigger) çapalı ekleme/çıkarma serbest. ID'li silme ancak açık izin + kanıtlanmış motor kuralıyla.
  3. Sayılar (ID, slot, global, yazmaç) yalnız PLAN aşamasında atanır; HIR ve LIR sayı taşımaz.
  4. `uw.lock` yalnız UW deltasını ve Native taban hash'ini taşır; TaleWorlds adları/sırası depoya girmez.
  5. `build_module.bat` çağrılmaz; `process_*` adımları staging'de tek tek, çıkış kodu ve çıktı denetimli koşar; `native.baseline` dışı ERROR/WARNING = hata.
  6. `ID_*.py` ve `variables.txt` tohumu derleyici tarafından önyazılır; kitin yazdığıyla fark = iç hata.
  7. Motor davranışına dayanan karar, oyun sondası yapılıp sonucu `docs/KNOWLEDGE.md`'ye yazılmadan KESİN sayılmaz.
  8. Süre birimsiz yazılamaz; `when` aralıksız yazılamaz.
  9. Python 2.7 her koşuda `-B -E -s` ile, her derlemede yeniden kurulan temiz staging'de çalışır (`.pyc` ve kit `ID_*.py` kopyalanmaz); sarmalayıcılar import anında hesap yapmaz; kit klasörüne yazılmaz; `process_line_correction.py` asla çalıştırılmaz.
  10. Gidiş-dönüş testi tek başına yeterli sayılmaz; yazıcı Native verisiyle yeniden yazdırma testinden geçer.
  11. (Manus değerlendirmesi) İki staging: atlas kitin kendi `ID_*.py`'leriyle okunur; build staging'de `ID_*.py`'leri UW önyazar. Native modüller import anında `ID_*` okuduğu için bu sıra zorunludur.
  12. UW'nin yeni girdisi Native adıyla çakışamaz (hata); "Native'i yamala" ile "yeni kayıt" ayrı eylemlerdir.
  13. `uw_runtime` yalnız değişen yolu kopyalar (liste sığ, hedef girdi derin); diğer girdilerdeki paylaşılan nesnelere dokunulmaz.
  14. Native taban hash'i değişirse derleme durur; `ad#n`/`pin` otomatik yeniden eşlenmez, göç raporu verilir.
  15. Alt ajan kitte Python çalıştırırsa `-B` ile ve kit klasörüne yazmadan çalıştırır (bir kanıtçı kite 47 `.pyc` bırakmıştı).
- **Beklenen etki:** Native davranışı bozulmadan üstüne eklenir; numara çakışması ve bayat ID sessiz bozulmaları derlemede yakalanır.

## [2026-11-15] [strateji] Evrensel derleyici: amaca özel yerleşik özellik yok (sahibinin düzeltmesi)
- **Bulgu:** Meclis praven_start için `disable native.prologue` gibi amaca özel bir kısayol önermişti. Sahibi: "Hâlâ benim farazi hikâyeme göre yapıyorsun; prolog silici, sprint ekleyici gibi built-in fonksiyonlar yapmıyoruz, evrensel bir derleyici yapıyoruz; istenen her mod yapılabilmeli."
- **Karar:** Native'in her girdisi aynı genel mekanizmayla değiştirilir (`override <tür> <ad>`, `disable <tür> <ad>`, başa/sona ekleme). Amaca özel küme/komut (`native.prologue`, `native_features.toml`) yok. praven_start ve pilot mod yalnız **kabul testleridir**; derleyicide onlara özel kod olamaz.
- **Test:** Yeni bir özellik önerilince sor: "Bu, sahibinin örneğindeki tek bir duruma mı hizmet ediyor, yoksa her moda mı?" Tek duruma hizmet ediyorsa reddedilir; genel hali aranır.

## [2026-11-15] [strateji] Öncelik mimari; kurulum ve topluluk işleri en son
- **Karar (sahibi):** Bütün iş yükü mimariyi doğru ve kapsamlı kurmaya gider. Python 2.7 gerekliliği şimdilik kabul; `uw`'nin Python kurması, Python'dan kurtulma (Rust'a taşınmış `process_*`), paket ekosistemi, paylaşım gibi işler sonraki sürümlere.

## [2026-11-15] [yontem] Kümülatif bilgi tabanı: süz, biriktir
- **Bulgu:** Sahibi: "Bir milyon şeyin yüz binini, onun da en önemli on binini al; bu süreç on bin kez olunca inanılmaz, süzülmüş, uygulamaya hazır bilgi birikir." Dış raporlar (Manus, Perplexity) da bu amaçla verildi; onlara cevap yazılmaz.
- **Karar:** Her rapor/araştırma/muhakeme turunun sonunda kalıcı, kitte doğrulanmış, uygulanabilir bulgular `docs/KNOWLEDGE.md`'ye süzülür (kaynak dosya:satırla); doğrulanmamış iddialar ayrı işaretlenir ya da alınmaz. Ham rapor arşivde kalır, bilgi tabanına yalnız "kemik" girer. Aynı iddianın birkaç raporda tekrarı bağımsız kanıt sayılmaz.
- **Beklenen etki:** Her yeni oturum sıfırdan değil, birikmiş ve elenmiş bilgiden başlar.

## [2026-11-15] [strateji] LLM dostu dil ve LLM'e hazır hata çıktısı
- **Bulgu:** Sahibi Module System'i 12 LLM'le bile öğrenemedi; LLM'ler de Module System'de zayıf. UW büyük ölçüde LLM yardımıyla yazılacak.
- **Karar:** (1) Sözdizimi LLM'lerin iyi bildiği biçime (Python) yakın kalır; "akıllı" ama alışılmadık sözdiziminden kaçınılır. (2) Makine okunur tam referans üretilir (kitten otomatik + elle açıklama). (3) Her hata/log satırı tek başına anlaşılır: `.uw` dosya:satır, ne beklendi, ne bulundu, öneri. `uw report` LLM'e yapıştırmaya hazır paket üretir.

## [2026-11-15] [strateji] Öğretim gösterimle
- **Karar:** Belgelerin ana biçimi öğretici: her kavram = çalışan küçük örnek + oyunda ne göründüğü (ekran görüntüsü) + satır satır açıklama. Sözlük tipi referans ikincil (ve çoğunlukla LLM'ler için).

## [2026-11-15] [strateji] Hazır araç önce — somut liste
- **Karar:** Sürüm/geri alma = git (CLI ya da `gix`/`git2` crate), fark = git diff; ayrıştırıcı altyapısı = `rowan`/`logos`; hata gösterimi = `ariadne`; editör = VS Code + TextMate grameri + `tower-lsp`; test = `insta`. Bunların yerine "kendimiz yazalım" önerisi ancak meclis kararıyla.

## [2026-11-15] [strateji] Katı derleyici
- **Karar:** Derleyicinin "uyarı" kategorisi yok sayılarak geçilmez: şüpheli her durum hata. Gevşetme yalnız açık, satıra özel ve gerekçeli bir işaretle (`#[allow(...)]` benzeri) mümkün. Kimlikler ASCII İngilizce; değilse hata.

## [2026-11-15] [strateji] Bilgi tabanı: konu başına dosya + kanıt etiketi
- **Karar:** Kalıcı Module System/motor bilgisi `docs/bilgi/<konu>.md` dosyalarına; her iddia [KİT]/[DENEY]/[MOD]/[İDDİA] etiketi taşır; karar yalnız [KİT] ya da [DENEY]'e dayanır. Dış raporlar ve örnek modlar ham maddedir, süzülmeden girmez. Bağlantılar düz Markdown (GitHub + Obsidian). `docs/KNOWLEDGE.md` tuzak günlüğü olarak kalır.
- **Neden:** Ajan yalnız ilgili konuyu okur; sahibinin "binlerce fikirden süzülmüş kemik bilgi birikir" ilkesinin dosya karşılığı.

## [2026-11-15] [strateji] Sahibinin sözü ham girdidir
- **Bulgu:** Sahibi açıkça: "Cevaplarımı nihai sonuçmuş gibi yazma; muhakeme et, süz, sisteme uygun biçimde belgele. Sisteme ters bir şey de diyebilirim."
- **Karar:** Sahibinin beyin fırtınası cevapları VISION'a "(süzüldü)" etiketiyle, sistem diline çevrilmiş ve mimariyle uzlaştırılmış halde girer; mimariyle çelişen öneri doğrudan uygulanmaz, meclis girdisi olarak `docs/arsiv/MECLIS_GUNDEMI.md`'ye yazılır ve sahibine nedeni sade anlatılır. Değişmeyen tek şey sahibinin istediği **sonuç**.

## [2026-11-15] [arac] DeepSeek'e iş verme: el-göz bağlama, bilgi ver, ölç, evril — (yerini aldı: 2026-11-28 sahibi: DeepSeek yok, kodu Claude yazar)
- **Bulgu (sahibinin önceki deneyimi):** Çok ayrıntılı "şuraya git, şunu yap, yalnız şuraya bak" tarifi + thinking kapalı = zarar: model dosyaları keşfedemedi, düşünemedi, rastgele salladı. Motoru bilmeyen model değişken/işlem adlarını tahmin etti (bu projede en tehlikeli hata).
- **Karar:** (1) `delegate.providers.deepseek.thinking: true` kalır; (2) tarif hedef + kabul testi + doğrulanmış "Known facts" verir, yolu dikte etmez; dosya ipuçları sınır değil başlangıçtır; (3) Warband/Module System bilgisi işçiye **erişilebilir** olur (`docs/bilgi/`, `kit-meta/`, atlas JSON, kitin kendisi) ve tahmin yasaktır: bulamazsa "blocked" (kurallar `docs/tasks/README.md` 7-9); (4) şerit sayısı, tarif uzunluğu, rapor şablonu ve yoğunluğu sabit değil: her turda ölçülür (kabul oranı, geri gönderme, maliyet/iş, hata türü) ve ofis kendini ayarlar (`autonomy.office.autoTune`); sahibi en çok 8 eşzamanlı şeridi örnek verdi.

## [2026-11-15] [strateji] Ad uydurma yasağı (Claude dahil)
- **Bulgu:** Claude sahibine örnek verirken `tavernkeeper.greeting` diye kitte olmayan bir ad uydurdu; sahibi yakaladı. Kitte `"lord_talk"` 74 satırda ortak — tahminle doğru satır bulunamaz.
- **Karar:** Belgede, örnekte, tarifte ve derleyicide Native'e ait her ad kitten/atlas'tan alınır; uydurma örnek ad ancak açıkça "(uydurma örnek)" diye işaretlenir. Derleyici okunaklı ad üretmez; okunaklılık araçlarla (tablo, `uw find`, `--debug` kimlik gösterimi, editör) sağlanır.

## [2026-11-15] [strateji] Gözetimsiz döngü kuralları (sahibinin talimatı)
- **Soru yok:** `/loop` açıkken sahibine soru sorulmaz, onay beklenmez. Belirsizlikte güvenli varsayılan seçilir, gerekçe `.evrim/otonom/GUNLUK.md`'ye; sahibinin bakması gereken kritik şey sabah raporunun **ilk satırlarına** sade dille.
- **Oyun deneyi:** oyunu açmayı gerektiren her şey `docs/CHECKUP.md` > "Oyun deneyi kuyruğu"na tek tek, adım adım yazılır; döngü onu beklemeden deney gerektirmeyen işe geçer. Deney sonucu gelmeden ona dayanan karar kesinleşmez.
- **Meclis:** mimariyi/sözdizimini kesinleştirecek bir noktaya gelinince (ör. Faz 1 gramerinden önce `docs/arsiv/MECLIS_GUNDEMI.md` > Sözdizimi) döngü meclisi **kendisi** toplar (`MECLIS_GUNDEMI` talimatıyla, kota kurallarıyla), kararı işler, sahibine raporda anlatır.
- **DeepSeek bütçesi:** toplam tavan `delegate.totalBudget` (15$). Döngü harcamayı `delegate.stateDir` kayıtlarından toplar; tavanın %80'inde yeni şerit açmaz, kalan işi Claude'a ya da sonraya bırakır ve raporda söyler. `dailyBudget` (başlangıç 2$) kabul oranına göre kendisi ayarlanır.  [GEÇERSİZ 2026-11-28: DeepSeek yok, kodu Claude yazar]

## [2026-11-15] [mimari] Sözdizimi: süslü parantez (sözdizimi meclisi, hafif: mimar + risk koltuğu, oybirliği) — (sözdizimi artık: DIL_V1 donmuş (2026-11-29); bu karar DIL_V1 ile çelişmediği ölçüde tarihçedir)
- **Bulgu:** Sahibi ve modcular UW'yi çoğunlukla LLM/forum çıktısı yapıştırarak yazacak; yapıştırmada girinti bozulur, parantez bozulmaz. Sahibi C biliyor ve parantezi kendisi önerdi.
- **Karar:** Bloklar `{ }`. Ayırıcı satır sonu ya da `;` (ikisi de serbest; parantez/virgül açıkken satır sonu bitirmez). Yorum `//`, `/* */`; yapıştırma dostu olsun diye `#` da kabul. Native işlemleri `ad(a, b)` biçiminde, adlar kitteki gibi (`p_town_6`, `$global`, `:yerel`, `"metin"`). Faz 1 yapıları: `mod <ad>`, `override menu <menü> { on enter { ... } }` (giriş gövdesini değiştirir), `on game.<kanca> { ... }` (Native kanca script'inin sonuna ekler).
- **Risk koltuğunun şartı (bağlayıcı):** ayrıştırıcı asla yalnız "beklenmedik dosya sonu" demez; kapanmamış `{`'nin satırını gösterir; Python/JS tarzına (`:` ile blok, `if (x) {`) tek satırlık düzeltme önerir; sekme/CRLF/akıllı tırnak yapıştırması aynı sonucu verir.
- **Beklenen etki:** yapıştırılan kod çalışır ya da hatası tek satırda anlaşılır.

## [2026-11-15] [yöntem] Native'e dokunan karardan önce kullanım verisine bakılır (sahibinin önerisi)
- **Bulgu:** `uw explain` / `uw browse` her Native kaydının nerede tanımlandığını ve hangi işlemle kimin kullandığını veriyor (ör. `menu_start_phase_2`: Native'de hiçbir yerden çağrılmıyor → motor açıyor; D4 bunu doğruladı).
- **Karar:** Ajan bir Native kaydını değiştirmeyi, kesmeyi ya da bir motor davranışını varsaymayı önermeden önce `uw explain <ad>` (ya da modeldeki ters dizin) ile kullanım yerlerini kontrol eder ve önerisinde bunu anar. Akış şeması (ROADMAP) gelince aynı kontrol şemadan yapılır.
- **Beklenen etki:** "bunu kapatırsam ne bozulur" sorusu tahminle değil veriyle cevaplanır.

## Kullanıcı kılavuzu (sahibi, 2026-11-15)
- **Karar:** `docs/kilavuz/UW_KILAVUZU.md` sahibinin okuduğu Türkçe UW kılavuzudur. Dile ya da `uw` komutlarına görünür bir şey eklenen her turda kılavuzun ilgili bölümü aynı turda güncellenir (yalnız yeni olan; baştan yazma yok). Her yeni dil özelliğinin tarifi "kılavuza şu bölümü ekle" adımını ve bir altın testi (`crates/uw_cli/tests/golden/`) içerir.
- **Beklenen etki:** belge kodla aynı anda büyür; sahibi Module System bilmeden kılavuzdan mod yazar.

## [2026-11-15] [mimari] Gramer 2: ifadeler, if, menü dili (hafif meclis: mimar + risk, oybirliği)
- **Karar:** `docs/arsiv/meclis-yon1-yon2/gramer-2-oneri.md` (1-7. bölümler) bağlayıcıdır: `$x = ifade`, `+= -= *= /= %=`, `if / else if / else`, `and/or/not` (Python önceliği), `override menu_x { text "…"; on enter {…}; option id "metin" [when …] [after|before id] {…}; change option id {…}; remove option id }`, `new menu_x "metin" {…}`. İndirgeme `uw_lower`'da; ara yereller `:_uwN`; `not karşılaştırma` işleci ters çevirir (neg|lt tuzağı).
- **Beklenen etki:** modcu menü metnini, seçenekleri, koşulları ve yeni menüleri Module System bilmeden yazar; her yapı altın testle ve kılavuz bölümüyle gelir.

## [2026-11-15] [strateji] OHAL: yalnız universal_warband (sahibinin sözü)
- **Karar:** Sahibi OHAL ilan etti: uzun süre yalnız bu proje geliştirilir, diğer projeler (pdfcanavari, Fotosop) mühürlü. Bu proje makinedeki kota payında öndedir (`autonomy.share.weight` 3, haftalık tavan %90). Sıra kaydında yabancı ya da test kaydı engel olursa (SIRA_DEGIL) nedeni bulunur, OZET'e yazılır.

## [2026-11-15] [verimlilik] Bağlamı koru: devir raporu + yeni oturum (sahibinin tavsiyesi)
- **Karar:** Her çevrim sonunda OZET ve GUNLUK zaten yazılır; ek olarak oturum bağlamı ~400 bin tokeni geçince döngü `docs/meclis/DEVIR.md` en üstüne kısa devir notu (açık şeritler, yarım işler, sıradaki adım) yazar ve işi yeni bir oturuma devreder (start_session, fresh, istem: otonom döngüyü sürdür). Yeni oturum çevrim kilidini alınca eski oturum döngüsünü durdurur (kilit çift çalışmayı önler: MESGUL).
- **Beklenen etki:** her çağrı küçük bağlamla çalışır, kota daha çok işe gider.
> Not (2026-11-29): "~400 bin token" eşiği geçersiz; bağlam ~250k civarında yeni oturum açılır (bkz. Sınav güdümlü karar madde 5 ve DERSLER).

## [2026-11-15] [mimari] Yön 2: proje modeli, kayıt biçimi, require/attempt (büyük meclis, 4 koltuk) — (kısmen yerini aldı: `base="native"|"project"` → DIL_V1 §9 base native|empty)
- **Bulgu:** İşlem bloklarının %100'ü UW'ye çevrilip birebir dönüyor (9113/9113); satırların %7,3'ü Native biçimli (ara hesaplı `try` kolları, blok ortası koşullar). Sahibi "Native'in kendisi UW olsun" istedi.
- **Karar:** `docs/arsiv/meclis-yon1-yon2/YON2-KARAR.md` bağlayıcıdır. Özet: (1) veri kayıtları tek genel biçim `<tür> <kimlik> { alan değer }`, şema `kit-meta/records/<tablo>.toml` (elle tutulan veri; her alan kit açıklamasına bağlı); tur 1 ham ve kayıpsız, tur 2 okunaklı alanlar (bilinmeyen bit açık `raw` artığı); slotlar kayda girmez. (2) İki kip: `base = "native"` (yama) / `base = "project"` (proje tabloların sahibi); karışmaz; iskelet kipinde silme = `uw.lock` tombstone, aralık tablolarına ekleme P7'ye kadar hata; kabul = 27 tablo `.txt` bayt eşitliği + kayıtlı oyun deneyi. (3) `require <koşul>`, `attempt { } else attempt { } else { }` ve `for <değişken> in <tür>(…) { }` (tür = kitin `try_for_<tür>` işlemi; YON2-KARAR §8); `try` kelimesi, ön-hesaplı `if`, `first/or` reddedildi. (4) L2 `lib/` ilkesi kabul (UW kaynağı, derleyici genel), iş P6'da.
- **Ad kuralı daraltıldı:** derleyici ad üretmez; çevirici adı yalnız kitten seçer (kimlik, kit sabiti, kit açıklaması), tekil değilse kimlik/sayı kalır. Klasör/dosya adı Native kimliği; görünen addan ad ancak her derlemede tekillik denetimiyle.
- **Beklenen etki:** Native'in tamamı okunaklı ve kayıpsız UW projesi olur; her adım makine ölçümüyle (gidiş-dönüş, bayt eşitliği) kabul edilir.

## [2026-11-16] [strateji] Önce temel, sözdizimi en son (sahibinin sözü) — (yerini aldı: DIL_V1 donmuş (2026-11-29))
- **Bulgu:** Sahibi: dil kolay yazılmalı, kafaya oturmalı; "temeli kursak, en son derince sözdizimine karar versek?" Derleyicinin içi sözdiziminden bağımsız ara yapıyla çalışıyor; geri çevirici her şeyi yeniden basabildiği için sözdizimi değişikliği projelere otomatik taşınabilir.
- **Karar:** Yön sabit: oyunda görünen adlar, nesne mantığı (`player.gold`), tek iş tek satır, Native kaçış kapısı (`docs/arsiv/meclis-yon1-yon2/kolay-dil-taslak.md`). Yazım ayrıntıları **geçici**; son sözdizimi meclisi, ad katmanı + anlam kütüphanesi + olay altyapısı çalışınca gerçek örneklerle toplanır. Bu arada sözdiziminden bağımsız temel kurulur.
- **Beklenen etki:** Sözdizimi tartışması işi durdurmaz; karar, çalışan örnekler görülerek verilir.

## [2026-11-21] [mimari] YÖN-3: dünya durumu derleyicisi (meclis, sahibinin yetkisiyle) — (arşive alındı; yerini aldı: "maden" kararnamesi ve "Kelimeler oyundan gelir")
- **Bulgu:** YÖN-2 her isteğe ayrı Rust yolu açtı (owner, lord…); opencode taslağının "yapı zinciri şeması" aynı hastalığın elle tablo hâli (T-117 sabit dizi). Kâğıt kapıları kitin kapsamını ölçtü, dilinkini değil.
- **Karar:** `docs/arsiv/meclis-yon3/KARAR.md`. Modcu varlık + bağ + başlangıç değeri yazar; `base = native|empty`; katkılar (`new/override/disable/like`) 27 tabloda tek yoldan; Native `game_start` derleme anında kuru yorumlanır (snapshot + bağımlılık izi), elle zincir tablosu YASAK; `auto` = sorumluluk devri, raporlanır; özel satır için yeni Rust yolu açılmaz; kolay sözcükler `lib/*.uw`'de. Bitti = `uw coverage` (golden `covers:` ile gümüş/altın) + kör istek sınavı (`git diff crates/` boşken) + Native yeniden üretim ve sıfırdan kurulum sınavları.
- **Beklenen etki:** Yeni istek derleyiciye kod eklemeden yazılır; ilerleme tek sayıyla ölçülür.
## [2026-11-21] [mimari] YÖN-3 dil katmanı: üç kat, tek dil (dil meclisi) — (arşive alındı; yerini aldı: "maden" kararnamesi, `CORE-v0.md` ve "Kelimeler oyundan gelir"; aktif sözlük kuralları `docs/dil/D3-SOZLUK.md`)
- **Bulgu:** Proje kipinde Module System'in tüm gücü ham olarak var; eksik olan onu Module System bilmeden yazabilmek. Kör sınavda 8 mekanikten hiçbiri özelliğe özel derleyici yaması istemedi; işlemlerin %88,7'si kitten otomatik okunur ada kavuşuyor.
- **Karar:** `docs/arsiv/meclis-yon3/dil/KARAR-DIL.md`. K2 elle tasarlanan küçük çekirdek (~12 kavram, sabit anahtar kelime listesi), K1 kitten OTOMATİK söz dağarcığı, K0 ham işlem. Feature = dosya; olaylar yoklamasız (derleyici üretir); tek HUD yöneticisi; her kavrama tek ad; kitte doğrulanmamış motor sözcüğü yasak; kolay sözcük tek tek elle eklenmez.
- **Beklenen etki:** Yeni mekanik derleyiciye dokunmadan bir feature dosyasıyla yazılır; kolaylık "kavram sızıntısı" ile ölçülür.
## [2026-11-21] [mimari] Maden meclisi: dil çekirdeği (4 koltuk, kör; 17 gerçek mod kanıtı) — (yerini aldı: DIL_V1 + ROADMAP (2026-11-29); D0–D9 sırası geçersiz, arşivde `docs/arsiv/meclis-maden`)
- **Bulgu:** 17 açık kaynak modun hepsi aynı genel altyapıyı elle kurmuş: nesnede adlı alan (15/15), liste (15/15), zaman (14/15), arayüz (13/15), metin (11/15), girdi ve olay (9/15). Sahibi: "MS = assembly, UW = Python"; modlar "elmas madeni".
- **Karar:** `docs/arsiv/meclis-maden/KARAR.md`. Derleyicide **yalnız slot/tetik/id/yazmaç üreten şey**; std UW ile yazılır; Native önce salt-okunur görünüm; alan slotu `slots.lock`'ta sabit; tek gizli dağıtıcı; sürekli HUD tek presentation, açılır ekran başına bir; kabul ölçüsü "oyunda çalışıyor". Sıra D0 → D9 (ROADMAP). Maden programı M1-M6 kalıcı hat; mod kodu kopyalanmaz, yalnız davranış incelenir.
- **Beklenen etki:** Dil, gerçek modların ihtiyacından çıkar; mekanik başına derleyici yaması doğmaz.
## [2026-11-22] [yontem] Belge yaşam döngüsü (sahibinin endişesi: raporlar unutulmasın, eskisi yenisine karışmasın)
- **Bulgu:** DEVIR üst üste yığılmış 8 "ÖNCE BUNU OKU" bölümüyle 42 KB'a çıkmıştı; ROADMAP'in 69 açık maddesinin 56'sı eski yönlerdendi; "Yapılmayacaklar" yeni kararlarla çelişiyordu; meclis kökünde 3 farklı dönemin belgeleri karışıktı.
- **Karar:** (1) **Tek giriş: `docs/HARITA.md`.** Her belge orada bir satırla durur (ne, durum, ne zaman okunur); haritada olmayan ya da haritada olup diskte olmayan belge `cargo test`'i kırar (`crates/uw_cli/tests/docs_map.rs`). Yeni belge = aynı commit'te harita satırı. (2) **Üç katman:** *canlı* (DEVIR, ROADMAP, PROGRESS, VISION, CHECKUP, CHANGELOG: kısa tutulur, ezilerek güncellenir), *başvuru* (yalnız iş gerektirince, `grep` ile), *arşiv* (`docs/arsiv/`, varsayılan olarak okunmaz). (3) **Ezerek güncelle:** DEVIR her oturum sonunda baştan yazılır (~50 satır), alta eklenmez; PROGRESS son 10 kayıt; ROADMAP yalnız güncel sıra. (4) **Yerini alan arşive:** yön değişince eski karar/plan `git mv` ile `docs/arsiv/`'e, bağlantılar betikle yeni yola çevrilir, haritaya "yerini alan" yazılır; hâlâ geçerli kural önce KARARNAMELER/ARCHITECTURE/KNOWLEDGE'a taşınır. (5) **Tek sahip:** her gerçeğin tek bir canlı evi var; başka belge onu kopyalamaz, bağlantı verir. Çelişkide en yeni geçerli karar (haritada "en güncel" işaretli) kazanır. (6) **Bakım:** her tur sonunda DEVIR yeniden yazılırken harita ve ROADMAP'e bakılır; KARARNAMELER'de geçersizleşen madde silinmez, başlığına "(yerini aldı: …)" eklenir.
- **Beklenen etki:** Oturum başında okunan şey küçük ve güncel kalır; hiçbir rapor sessizce kaybolmaz; eski plan yeniyle karışmaz.
## [2026-11-22] [mimari] Kelimeler oyundan gelir (sahibinin sözü; cooldown ve ölçü kararları sahibinin yetkisiyle Claude'un)
- **Bulgu:** Alex koşu hatası düzeltilirken derleyiciye elle `agent.moving` (0,5 m/sn eşikli) eklendi. Kitte `agent.speed` (gerçek hız, `agent_get_speed`) zaten vardı; elle yazılan `agent.speed` ise kitin bu adını hız çarpanı anlamıyla ezmişti (kitin adı `agent.speed_modifier`). Yeni dil (`uw_core`) kitten üretilen 1060 işlemlik sözlüğü (`kit-meta/easy/ops.json`) hiç kullanmıyor, yalnız elle yazılmış 8 kelimeyi biliyor. Raporlardaki "%60" eski hedefe göreydi; ölçülen kapsama %3,8 (`uw coverage`).
- **Karar:** (1) **Sözlük kitten gelir.** Yeni dilin motor kelimeleri `kit-meta/easy/ops.json`'dan (işlem adı, tür: property_get/set, condition, method, function) okunur; adlar kitin kolay adlarıdır. `kit-meta/core/properties.toml` yalnız kitin adlandıramadığı **mekanizma** için kalır (ör. `player.agent`), içinde eşik, sayı ya da anlam olmaz; her elle satır, kitte aynı adın olmadığını ve neden gerektiğini yazar. Bir test, elle satırın kitin bir adını başka anlamla ezmesini kırar. (2) **Anlamı modcu kurar:** "yürüyor mu" = `agent.speed` sıfır değil; konum/hız gibi vektör değerlerin `.x .y .z` ve uzunluğu genel dil olanağıdır (Python'daki `abs`, `len` gibi), mekanik değildir. (3) **`cooldown` dilden çıkar.** Dilde süre değeri (`2 seconds`), şimdiki zamanı okuma ve `every`/`after`/`while`/`per second` kalır (zaman genel olanaktır, VISION sınır kuralı); "hazır olma anı = şimdi + süre" modcunun kodudur, isteyene std'de (D9) UW ile yazılmış `cooldown` gelir. (4) **İlerleme iki ölçüyle raporlanır, ikisi de komut çıktısından:** (a) `uw coverage` (yeni dil için de ölçülür), (b) sahibinin sınav listesi (ROADMAP > "Sınav listesi"): her madde derleyiciye dokunmadan yalnız UW ile yazılıp oyunda çalışınca işaretlenir. Bunların dışında yüzde yazılırsa "tahmin" diye etiketlenir; eski OZET'ten sayı taşınmaz. (5) **Rapor bekçisi:** derleyiciye (properties.toml, anahtar kelime, `lower/`) yeni kelime ya da davranış ekleyen her tur, PROGRESS/OZET'te "Dile eklenen kelime" satırı yazar ve turnusolu cevaplar: "Derleyiciyi yazan bu örneği hiç duymamış olsaydı bu kelime yine olur muydu, kitte adı var mı?"
- **Beklenen etki:** Örnek çalıştırmak için derleyiciye kelime eklenmez; modcu motordaki her şeyi kitin adıyla bulur; ilerleme sayısı gerçeği gösterir.
## [2026-11-28] [yontem] Geliştirme düzeni de depoda (sahibinin kararı)
- **Bulgu:** 2026-11-26 açık sürümde geliştirme dosyaları (`.evrim/`, beceriler, `AGENTS.md`, iç belgeler) yalnız yerelde tutulmuştu; GitHub'dan indiren biri boş bir claudevolution ile başlıyordu, `docs_map` testi de temiz kopyada kırılabiliyordu.
- **Karar:** (1) Geliştirmeyle ilgili her şey commit edilir ve push edilir: `.evrim/` (config, otonom hafıza, receipts, metrics), `.claude/.codex/.agent` becerileri, `AGENTS.md`, `CLAUDE.md`, bütün `docs/`. (2) Makineye özgü olanlar `.gitignore`'da kalır (paketin `gitignore.add` listesi + `.evrim/lanes/`); üçüncü taraf mod kaynakları, oyun metni taşıyan örnek veri ve oturum dökümleri depoya girmez. (3) **Her push'tan önce** eklenen dosyalar kullanıcı adı/yol (`C:\Users\<ad>` → `~`), e-posta ve anahtar için taranır. (4) Depo binlerce kişinin önündeymiş gibi yazılır: dışa bakan metin (README, commit, CHANGELOG) İngilizce, üçüncü şahıs, ölçülü; iç belgeler Türkçe kalabilir ama argo, laubali alıntı yok.
- **Beklenen etki:** Temiz kopya kaldığı yerden devam eder; depo profesyonel görünür, kişisel bilgi sızmaz.
## [2026-11-28] [yontem] Sınav güdümlü büyük adım (sahibinin kararı; önceki örnek güdümlü düzenin yerini alır)
- **Bulgu:** Üç hafta boyunca haftalık kota %96'ya kadar kullanıldı; belge ve teori büyüdü, ama modcunun eline genel dil gücü geçmedi. Özellikler örnek uğruna eklendi (stamina), dilin çekirdeği (bellek, türler, nesne modeli, veriden kurulan ekran) hiç kurulmadı. Aynı oyuncu `player.agent` ve `troop.player` diye iki ayrı yoldan yazılıyor.
- **Karar:** (1) İlerleme ölçüsü dil sınavıdır: UW ile yazılıp derlenen ve oyunda çalışan gerçek programlar (menüde hesap makinesi, sıralama, envanter tablosu, mini tablo programı). Her sınav ROADMAP "Sınav listesi"ne yazılır, geçince işaretlenir. (2) Çekirdek tasarım (bellek modeli, türler, tek nesne modeli, canlı değer) bir kez ve kısa meclisle kilitlenir, aynı oturumda koda geçilir; sonra bellek+liste → kayıt → tek nesne → veriden ekran sırası. (3) Her oturum en az bir yapı taşını uçtan uca bitirir; örnek için derleyiciye özel dal eklenmez. (4) Belge diyeti: oturum başına tek PROGRESS kaydı + DEVIR; yeni plan/rapor belgesi açılmaz. (5) Bağlam ~250k'yı geçince oturum yenilenir.
- **Beklenen etki:** Kota görünür dil gücüne dönüşür; her hafta sonunda sahibinin oyunda deneyebileceği yeni bir program türü olur.
> Not (2026-11-29): Madde (2) "kısa meclisle kilitle, sonra bellek+liste → kayıt → tek nesne → ekran" sırası geçersiz; tasarım DIL_V1'de donmuş, sıra ROADMAP durakları. Sınav ölçüsü (1) ve belge diyeti (4) geçerli.
## [2026-11-28] [strateji] Alarm seviyeleri: KOD KIRMIZI = OHAL, KOD TURUNCU = Meclis (sahibinin sözü)
- **Karar:** (1) **KOD KIRMIZI (OHAL):** en yüksek öncelik; bütün kota bu projeye (2026-11-15 OHAL kararı). (2) **KOD TURUNCU (Meclis):** OHAL'in bir altı. Dil meclisleri (ilki: `docs/arsiv/meclis-cekirdek/GUNDEM.md`) için kota sınırı yoktur: tempo (`YAVAS`), haftalık tavan ve çevrim payı kapıları meclis işini durdurmaz; meclis gerektiği kadar alt ajan ve kanıt okuması kullanabilir. Tek teknik sınır: 5 saatlik pencere tükenmeden yarım işi diske yazmak (oturum ölmesin). (3) Meclis kararı çıkınca aynı oturumda koda geçilir; koda geçince normal tempo kuralları geri gelir.
- **Beklenen etki:** Dilin yönünü belirleyen karar kota yüzünden yarım ve aceleyle alınmaz.
## [2026-11-28] [mimari] Çekirdek Dil Meclisi: kapsatma ilkesi ve türlü değerler (`docs/arsiv/meclis-cekirdek/KARAR.md`)
- **Bulgu:** Derleyici değerin ne olduğunu yazıdaki kelimeden tahmin ediyordu (`player.agent.speed`); döngü değişkeni ve parametre hiçbir özelliğe ulaşamıyor, her bağlam ayrı kelime istiyordu (`mission.agents`, `troop.agent`… sahibinin itirazı).
- **Karar:** (1) P0 kapsatma ilkesi: N özel kelime yerine tek genel kural; yeni yapı bu sorudan geçmeden girmez. (2) Her değerin türü var; özellik/alan çözümü türe göre. (3) Tür adı = o türün bütün nesneleri (`for a in agent where …`); motor nesneleri kitin `try_for_*`'ıyla, kit tabloları atlas sayısıyla; bağlama özel koleksiyon kelimesi yok. (4) `player` tek nesne (yönler özellikten çözülür), liste C seçeneği, `let` canlı/`var` kopya. (5) Sıra: türlü değer+for → player+canlı let → liste → ilişki koleksiyonları → metin+ekran → kayıt/ızgara.
- **Beklenen etki:** Modcu bir kuralı bir kez öğrenir, her tabloya uygular; derleyiciye örnek uğruna kelime eklenmez.
> Not (2026-11-29): Madde (5) sırası (türlü değer → player → liste → …) geçersiz; sıra DIL_V1 + ROADMAP duraklarıdır (P0 ilkesi DIL_V1 §0'da korunur).
## [2026-11-29] [yontem] Yol haritası biçimi (Büyük Meclis v1, `docs/arsiv/meclis-v1/KARAR.md`; sahibinin isteği)
- **Bulgu:** Eski ROADMAP kısa madde listeleriydi (D0-D9 + sınav listesi); sahibi her adımı soruyor, ilerleme görünmüyordu; 9 sınav derlenip oyunda denenmeden yeni yapılar eklendi; sahibinin ilk oyun denemesi 5 sorun buldu.
- **Karar:** (1) `docs/ROADMAP.md` v1'e kadar **duraklardan** (A–O) oluşur; aynı anda tek etkin durak (⏵). (2) Her durakta sabit bölümler: amaç, neden şimdi, adımlar (tasarım/sözdizimi/derleyici/test/belge/sınav/kayıt uyumu ayrı), bağımlılık, bitti ölçüsü, bilerek yapılmayan, tarama notu. Adım kimliği `A3.2`; commit ve PROGRESS onu anar. (3) Bitti = testli **ve oyunda**; yalnız derlenmek bitti değildir. (4) Etkin ve sonraki durak bağlayıcı ayrıntıdır; uzaktakiler taslak ayrıntıdır, sırası gelince **açılış taramasında** doğrulanıp yeniden yazılabilir (nedeni PROGRESS'e tek satır). (5) Her durak **durak sonu taramasıyla** kapanır (ROADMAP başındaki 7 maddelik liste: oyun deney turu + gerileme, kod okuması, üç ölçü komuttan, kayıt uyumu, belge, derlem kanıtı, bulguların yerleşimi). (6) Yeni iş amacına hizmet ettiği en erken açık durağa adım olarak girer; uymuyorsa "Bekleyen havuz"a, havuz her durak sonunda boşaltılır. (7) Yeni dil yapısı durağın tasarım adımında küçük meclisle (mimar + risk, P0 + turnusol) kilitlenir, karar adımın altına tek satır; ayrı plan belgesi açılmaz. (8) ROADMAP baştan yalnız durak sınırında ve meclisle yazılır; durak içinde yalnız işaretler ve eklenen adımlar.
- **Beklenen etki:** Sahibi nerede olduğumuzu ve v1'e ne kaldığını tek sayfada görür; yarım iş oyunda birikmez; uzun plan eskimeden yaşar.
## [2026-11-29] [mimari] Dil tasarımı donmuştur: `docs/meclis/v2/DIL_V1.md` (Büyük Meclis 2)
- **Bulgu:** Dil üç kez yön değiştirdi; her durak kendi küçük tasarımını yapınca yapılar birbirini bozuyordu (iki ön yüz, iki `while` anlamı, üç `ui.` anlamı, sessiz "bilinmeyen = sayı").
- **Karar:** (1) UW v1'in sözdizimi, tür/değer modeli, olay/zaman modeli, modül/etkinlik, Native ezme ve kayıt sözleşmesi `DIL_V1.md`'dedir; kod ona uyar, tersi değil. (2) Yeni dil yapısı ya da kelime yalnız meclisle (mimar + risk + kırmızı takım; P0 + turnusol) önce `DIL_V1.md`'ye, sonra koda girer. (3) Motor davranışına dayanan madde `[DENEY]` etiketini deney sonucu gelene dek taşır; deney sonucu yalnız önceden yazılmış seçenekler arasında seçer. (4) `DIL_V1` ile masa dosyaları (`v2/calisma/E4/`) çelişirse `DIL_V1` geçerlidir.
- **Beklenen etki:** Yol haritasının her adımı yalnız kod işidir; uygulama sırasında tasarım tartışması açılmaz.
## [2026-11-29] [mimari] Native belleği ölçülür, tahmin edilmez (A0 kapısı)
- **Bulgu:** K1 (liste slotları Native ilişki dizisinde), K2 (`s60-67`/`pos56-63` Native'de kullanılıyor), K3 (`party.mill = 250` = Native ticaret fiyatı dizisi) bugün kayıt bozuyordu; testler yeşildi çünkü yalnız numara kararlılığını ölçüyordu. "Kitin en büyük sabitinin üstü boştur" varsayımı yanlıştı.
- **Karar:** (1) UW'nin kendi verisi `uwstore_*` gizli askerlerinde sütun düzeni; nesne alanı tabanı kit taramasından (`kit-meta/slot_bases.toml`: adlı sabitler ∪ `begin + max ofset`); yazmaç havuzu kitten ölçülür (`kit-meta/registers.toml`), `s64-67` ve `pos63` her durumda yasak. (2) "UW ataması Native aralığında = 0" ve "Rust'ta Native kayıt adı = 0" testleri her durağın kapanış kapısıdır. (3) Native'le paylaşılan belleğe ölçmeden yazan hiçbir yapı eklenmez.
- **Beklenen etki:** "Testler yeşil ama oyunda sessiz veri bozulması" sınıfı hata kapanır.
## [2026-11-29] [yontem] Kapalı kelime listesi ve dört kapsam rakamı
- **Karar:** (1) Dil kelimeleri `DIL_V1.md` §2'deki kapalı listedir; `uw_core/tests/keywords.rs` ayrıştırıcıdaki her kelimeyi listeyle karşılaştırır; listede olmayan sözcük özel dal alamaz (hata mesajı için bile). (2) Kapsam hiçbir belgede tek rakam yazılmaz: adlandırılan / indirilen / altın testle kanıtlı / oyunda kanıtlı, dördü birlikte, komut çıktısından.
- **Beklenen etki:** Gizli mekanik kelime ve yanıltıcı "%95,6" gibi tek rakamlar biter.
## [2026-11-29] [yontem] Yol haritası = yapım kitabı; gerileme setinde S1 (Büyük Meclis 2; v1 biçim kararını günceller)
- **Karar:** (1) `docs/ROADMAP.md` duraklarının her adımı dosya/crate + test düzeyindedir; her durakta giriş koşulu, tasarım kararı atfı (DIL_V1/CATISMA/masa), oyun sınavı, kayıt uyumu, riskler (deneyle kapanış), komutla bitti ölçüsü ve iş tahmini vardır. (2) Durak sırası A0 → A → B (B0 ilk) → C → E → D → F → … → O; değişikliği meclis ister. (3) Her durak sonu gerileme seti (`SINAVLAR.md` §8) + **S1 adımı** (kaydet → derle-değiştir → eski kaydı yükle) ile kapanır; kayıt uyumu M'yi beklemez. (4) Bir sınav "geçti" yalnız oyunda yazılır; altın test + kit derlemesi + `uw_sim` yeşili "oyuna hazır"dır.
- **Beklenen etki:** Kayıt kıran değişiklik ilk durakta yakalanır; sahibinin oyun saati yalnız motor davranışını kanıtlamaya harcanır.

## [2026-11-29] [yontem] Hiçbir şey silinmez; arşive nedeniyle taşınır (sahibinin kuralı)
- **Kural:** Eskiyen belge, bölüm, dal ya da kayıt **silinmez**; `docs/arsiv/`'e (`git mv` ya da sözcüğü sözcüğüne kopya)
  taşınır ya da yerinde "(yerini aldı: …)" işareti alır. Her taşımanın kaydı `docs/arsiv/README.md` sicilinde: ne, dönem,
  **neden kaldırıldı**, içinden kurtarılan kalıcı miras, yerini alan canlı belge. Git dalları silinmez; listesi ve nedeni
  arşiv kaydına yazılır (örnek ARS-14 `cv/T-*`).
- **Neden:** sahibi 2026-11-29: "Bu projede her şey neden-sonuç belirtecek; eski şeyleri silmeyelim, kritik bir durumda
  geriye dönüp bakmak gerekebilir."
- **Uygulama:** bir şeyi "gereksiz" bulan ajan onu silmez, arşive önerir ve nedenini yazar; birleştirilen dersler bile özgün
  tarih ve etiketlerini korur. İstisna yalnız sahibinin açık "sil" sözü.

## [2026-11-29] [yontem] Oyun bulgusu önce sınıflanır: mikro (sınav kodu) mı, makro (dil/derleyici) mı (sahibinin kuralı)
- **Neden:** sahibi deneyde gördüğü her şeyi süzmeden yazar; ayrımı Claude yapar. Ayrım yapılmazsa sınav programının eksiği
  derleyiciye "teste özel" kodla yamanır: dil gelişmez, Anayasa (mekanik kelime yasağı) delinir.
- **Mikro hata** = dil bunu ifade edebiliyor (gereken kit işlemi/alanı/kancası UW'den bugün ya da DIL_V1 ile yazılabiliyor) ama
  sınav programı yazmamış ya da yanlış yazmış. Örnek: kamp kurulunca harita simgesi değişmiyor, çünkü sınav kodu simgeyi
  değiştiren kit işlemini çağırmamış. **Düzeltme yalnız sınav kodunda** (`examples/alex` sahibinin onayıyla); derleyiciye dokunulmaz.
- **Makro hata** = (a) dil bunu ifade edemiyor (kit işlemi/alanı/kancası UW'den erişilemiyor, `ms { }` dışında yolu yok), ya da
  (b) derleyici yanlış Module System üretiyor (ör. K2 yazmaç çakışması), ya da (c) bir yapı DIL_V1'de yazandan farklı davranıyor.
  **Düzeltme genel kuraldır** (derleyici ya da DIL_V1, meclisle), P0 turnusolundan geçer; sınavın adı derleyicide geçmez.
- **Sınıflama testi:** "Bu davranışı Native nasıl yapıyor?" kitten bulunur (uydurulmaz) → "Aynısını UW ile birkaç satırda
  yazabiliyor muyum?" Yazılıp derlenir ve üretilen Module System okunur. Yazılabiliyor ve doğru üretiliyorsa **mikro**;
  yazılamıyor ya da yanlış üretiliyorsa **makro**. Kanıt (kit dosya:satır, üretilen satır) bulgunun yanına yazılır.
- **Sahibinin asıl ölçüsü:** "Sorun kampın çıkmaması değil; dilde karşılığının olmaması." Mikro hatada bile dilin o işi kolayca
  yazabildiği gösterilir (örnek satır); istenirse aynı yolla başka simge (şehir simgesi) de konabilmelidir.
- **Uygulama:** ROADMAP'teki her oyun bulgusu `[mikro]` ya da `[makro]` etiketi ve kanıtıyla durur; makro olanlar durak adımı,
  mikro olanlar sınav düzeltme listesi olur.

## [2026-12-02] [arac] CodeRabbit CLI kalıcı kod denetçisi ve ilerleme karar sistemi (sahibinin kararı)
- **Bulgu:** Büyük kod tabanında derleme ve birim testleri geçse bile sınır aşımı, erişilebilirlik (reachability), kayıt/slot çakışması gibi gizli hatalar gözden kaçabiliyor; tüm repoyu/belgeleri taratmak ise gürültü ve limit tüketimi yaratıyor.
- **Karar:** (1) CodeRabbit CLI (`.coderabbit.yaml` V2 şeması) projede kalıcı olarak yer alır; `path_filters` yalnızca ağır arşiv/üretilmiş/gürültülü klasörleri (`docs/arsiv/`, `docs/tasks/`, `docs/bilgi/`, `docs/meclis/v2/calisma/`, `.evrim/`, `.agent/.claude/.codex/`, `kit-meta/`, `assets/`, `*.lock`, `tests/fixtures/`) dışlar; yaşayan bağlam belgeleri (`README.md`, `AGENTS.md`, `docs/VISION.md`, `docs/ARCHITECTURE.md`, `docs/ROADMAP.md` vb.) açık kalır ve `path_instructions` ucu açık ilke düzeyinde tutulur ki araç bağlamı okuyup kendi serbest analizini yapabilsin. (2) **Otomatik çalışma:** Kod dosyası değişen her aşamada ajan sahibinin hatırlatmasını beklemeden kendiliğinden iş başında `$startCommit = git rev-parse HEAD` alır; yerel testler yeşil olup commit atılınca `coderabbit review --agent --committed --base-commit $startCommit --gate major` doğrudan terminalden okunur (rapor dosyası yazılmaz; geçici yerel `coderabbit-rapor*.md` `.gitignore`'da kalır, kişisel yol asla depoya girmez). (3) Saatlik 10 inceleme limitini korumak için yalnız README/belge/`.md` değişen commit'lerde çalıştırılmaz, küçük düzenlemeler birleştirilir ve `--use-credits` izinsiz kullanılmaz. (4) İlerleme karar sistemi: Temiz/Hafif (`exit 0`) → yararlı minor'ları düzelt, ROADMAP'e devam; Normal (`1–3 major` / `1 critical`) → düzelt, testle, ROADMAP'e devam; Yüksek Hata (`≥ 4 major` / `≥ 2 critical` / veri kaybı-bellek riski) → ROADMAP durur, tümü düzelip `--fresh --gate major` ile doğrulanınca devam; aynı diff'te en çok 2 döngü (patinaj freni). (5) Diff yokken tam tarama gerekirse `master`'a sahte commit atılmaz, geçici orphan dalda boş commit üzerinden taranıp dal silinir. (6) **Evrimsel kullanım:** CodeRabbit'in gerçek yarar/yanlış-pozitif gözlemleri oturumlar boyu `.evrim/otonom/DERSLER.md` ve `GUNLUK.md`'ye kaydedilerek yapılandırma ve kullanım alışkanlığı sürekli iyileştirilir.
- **Beklenen etki:** Yerimizde saymadan "yaz → CodeRabbit denetle → düzelt → ROADMAP'e devam" döngüsüyle hem token verimi artar hem gizli mantık/bellek hataları erken yakalanır.

- **Kota freni (sahibi, 2026-12-05):** tek fren 5 saatlik plan limitidir (`get_usage`). `cv guard` haftalık/kalibre KOTA_FRENI ve KOTA_UYARI işi durdurmaz; 5 saatlik pencere %90'a yaklaşınca elindekini commit edip dur.

## [2026-12-05] [yontem] Tur verimi: limit = yük; büyük bağlamda oturum değiştirilir (ölçülmüş)
- **Bulgu (`python -I py/round_compare.py`, 10 pencere):** okunan her %1 plan limiti 0,37–0,44 yüke denk; yüzdeyi iş türü değil
  harcanan yük belirliyor. 2026-12-05 akşam turunda ana oturum ilk yarıda ort. 236k bağlamla çağrı başı 0,085, ikinci yarıda
  436k ile 0,114 yük harcadı; küçük bağlamlı yan oturumlar (110–157k) yaklaşık 0,07. 2026-11-30'da satırların çoğunu (3653) Claude kotası dışındaki
  DeepSeek yazdı. **Düzeltme (sahibi, 2026-12-05):** sahibinin hatırladığı "az limitle çok iş" turu 11-30 değil, **2026-12-05 sabah
  turudur** (tur 16–18: B3.1/B3.7, B2.7, B3.8 üç paralel alt oturumda + A1.1/A1.2); o turun ayrıntılı ölçümü henüz yapılmadı (DEVIR).
- **Karar:** (1) Ana oturumun bağlamı ~250k'yı (`get_usage` > context) geçince eldeki adım bitirilir, DEVIR yazılır, kalan iş yeni
  oturumda sürer. (2) Net tarifli kod adımı küçük bağlamlı yan oturuma verilir; ana oturum inceler ve birleştirir; aynı anda
  çok paralel oturum açılmaz. (3) Turlar kıyaslanırken `py/round_compare.py` kullanılır: yük, bağlam, taşınmamış yeni satır,
  yeni test; satır sayısı tek başına başarı ölçüsü değildir.
- **Beklenen etki:** aynı pencerede daha çok iş (akşam turunun ikinci yarısı 150k bağlamla sürseydi tahminen ~%17 puan az harcardı).
- **Sabah turu ölçümü (2026-12-05 gece, Sonnet denetimi, oturum dökümlerindeki `get_usage` okumaları):** sabah turu ~2 saatte
  5 saatlik limitin ~65 puanını yedi ("%30" bir okumayla desteklenmedi; haftalık yüzde olabilir), akşam 3 saatte 87 puan.
  Madde/%1: sabah ~0,12, akşam ~0,15; %1 başına yük her pencerede 0,37–0,44. Yani "sıçrama" verim değil, **iş yoğunluğuydu**.
  Sabahın gerçek üstünlüğü çağrı başına ucuzluktu: ana oturum ort. 213k (akşam 356k, tepe 571k), 3 paralel yan oturum, ana oturum
  yalnız birleştirdi. Kayıp: CodeRabbit yan oturum başına 4–11 kez (çağrıların ~%10'u); birleşmede iki dal imza çakışması.
- **Tarif (bundan sonra):** her oturum <250k; 2–3 paralel worktree, her biri tek madde + yazılı tarif (dosya alanı + test komutu,
  belge okutma yok); madde boyu ~1–2 saat; CodeRabbit madde sonunda bir kez `--gate major`, en çok 2 düzeltme; birleştirme
  bağımlılık sırasıyla, her birleştirmeden hemen sonra test; tur başı/sonu `get_usage` yüzdesi `metrics.jsonl`'a (bayat `quotaEnd`).

## [2026-12-05] [yontem] Madde ya kapanır ya bölünür ("yerinde sayma" çözümü, sahibi)
- **Bulgu:** 2026-12-05'te 5 madde "Kısmen" notuyla bırakıldı; README yüzdesi yalnız `[x]` saydığı için iş yapıldığı hâlde ilerleme
  kıpırdamadı (v1 %8,1, çekirdek %18,5).
- **Karar:** Bir madde tur sonunda ya `[x]` olur ya da **bölünür**: yapılan kısım `[x]`, kalan iş hemen altına `**<ID>k Kalan (<ID>):**`
  yeni madde olarak yazılır (ne kaldığı tek cümle). "Kısmen" notuyla açık madde bırakmak yasak. Alt ajan tarifleri "maddeyi kapat
  ya da kalanını `k` maddesine yaz" der. Turun sonunda `assets/readme/make-progress.ps1` `d` değerleri ROADMAP sayımından güncellenir.
- **Etki (ölçülmüş):** bölme sonrası v1 %10,7, çekirdek %24,6.

## [2026-12-05] [hedef] MS eşitlik kapısı (sahibi)
- **Sahibinin endişesi:** v1 bitince editörü açıp istediği modu yapamamak; UW'nin Module System'den geri kalması.
- **Karar:** ROADMAP O durağına O0.1–O0.5 "MS eşitlik kapısı" eklendi (motorun %100'ü, 3 gerçek mod yeniden yazımı, sıfırdan
  dönüşüm, VS Code + Zed ile sahibinin tek başına mod yazması, kaçış kapısı). Bunlar geçmeden v1 ilan edilmez. Her durak sonu
  taramasında `uw coverage` koşulur, "MS eşitliği %" PROGRESS'e yazılır; düşen ya da yerinde sayan eşitlik durak kapanışını durdurur.

- **Motor sınırı son karardır (sahibi 2026-12-06):** dolambaçlı en az 3 yol (gizli asker/parti, sunum/overlay, kare tetiği, tuş yakalama, kamera, menü zinciri, game_* kancası) kanıtla denenmeden bir mekanik 'yapılamaz' yazılmaz; amaç araçtan önce gelir.

## [2026-12-11] [yontem] İlerleme yüzdesi: ağırlıklı durak payı + kanıt merdiveni (sahibi istemi: "her adım eşit değil")
- **Bulgu:** Ham kutu oranı üç farklı cevap veriyor (%31,9 yalnız ana dosya / %52,9 arşivli / %24,7 ağırlıklı iddia); mevcut betiğin "test edilmiş"i metin taraması, `[~]` sayılmıyor, yazılmamış duraklardaki başlamış iş 0. Adımlar eşit değil ve kanıtları eşit değil.
- **Karar:** (1) Başlık = v1 **yeteneği** (VISION 2026-12-06 ölçüsü): S–O ağırlıkları toplamı 100 (S1 A0 3 A4 B0 4 B8 C6 E11 D8 F6 G9 H8 I8 J4 K4 L5 M5 N4 O2); P/Q/R, Bekleyen havuz ve MADEN hattı 0 — P sınavdır (kredi geri alır), Q meclis işi sahibi durakta yeniden açılır, R Codex yeteneğin parçası değildir. Ağırlık = iş payı (~oturum tahmini), önem değil; değişmesi sahip onayıyla olur. (2) Kredi merdiveni: yok 0 / audit 0,10 / iskelet+birim 0,30 / golden 0,60 / kit derlemesi 0,80 / oyunda (CHECKUP kaydı) 1,00; kutu yalnız maddenin kendi kapısı dolunca kapanır; "oyunda denenmedi" tavanı 0,80; kanıtsız `[x]` ölçümde 0,30 tavan; ikincil iş (araç/kapı/ölçü komutu) ana durağa yazılamaz; ilk geçen durak sahibi, bölme puan artırmaz, `[~]` sayılır. (3) `uw coverage` ayrı eksendir, başlığa toplanmaz; altın yalnız golden+doluluk+`coverage-gold.txt` üçlüsüyle. (4) Ölçüm yalnız dalga birleşiminde entegratörce; kayıt `docs/bilgi/ilerleme-yuzdesi.md` günlüğü + DEVIR tek satır + README badging satırı; tarihsiz/eski yüzde bayattır. Ayrıntı (gerekçeler, göç listesi, komutlar): `docs/bilgi/ilerleme-yuzdesi.md`.
- **Beklenen etki:** Tek sayı herkes için aynı çıkar; şişirme yolları (bölme, testsiz kutu, ikincil işi ana durağa yazma, bayat iddia) kapalı; P'nin bulgusu puan değil kredi geri alma olarak sisteme girer.

## [2026-12-18] [mimari] Klasör dayatması yok (sahibi, sert uyarıyla)
UW genel amaçlı dildir: derleyici, Studio ve araçlar hiçbir klasör adı ya da düzen dayatmaz. `.uw` dosyası proje kökünde, `ozellikler/` içinde ya da istenen derinlikte olabilir; `features/` ve `lib/` yalnız gelenektir. `import a.b` → `a/b.uw`, sonra eski `features/a/b.uw`; `import a.b as x` başka ad bağlar; aynı adlı dosyalar farklı klasörlerde olabilir (projede adla arama yok, Python gibi). Gizli klasörler, `target`, `node_modules` ve kendi `main.uw`su olan alt klasör (iç proje) taranmaz. Yeni her özellik keyfi yollarla çalışmak zorunda; "zorunlu kalsın mı" diye seçenek sunulmaz, kısıt kaldırılır. Kod: `crates/uw_cli/src/core_build.rs` `read_project`/`resolve_import`.

## [2026-12-18] [yön] Maksimum kapsam (sahibi, "aşırı önemli")
Her araç, menü, Studio paneli ve dil özelliği maksimum kapsam, verim ve kapasiteyle yapılır; "hızlı yazılmış, yarım kalmış" iş hatadır. Ölçü: o işin en olgun topluluk aracı (Morgh's Troop Editor, Thorgrim Map Editor, oyun içi Edit Mode, OpenBRF vb.). Bir şey tasarlanmadan ya da kabul edilmeden önce o aracın alanları, iş akışları, kısayolları ve yerleşimi listelenir; her eksik hata sayılır. Ayrık duran ama birleşmesi gereken paneller (ör. karakter stüdyosu + tablo editörü) birleştirilir. Sıra: envanter → oyunda kanıt → tam tasarım → yapım; "önce basit, sonra genişletiriz" yok. Ajan çıktısı da bu şüpheyle denetlenir. Büyük okuma/araştırma sahibinin ucuz ajanlarına (DeepSeek/OpenCode) verilir; Claude yalnız özetleri okur.
