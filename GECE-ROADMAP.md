# MARATON ROADMAP — TEK KOŞUDA HEPSİ (otonom, SINIRSIZ KOTA)

> **Bu dosya tek koşu boyunca çalışan bütün ajanların tek emir defteridir.**
> **5 güne yaymak YOK: 5 günün işi bu tek koşuda yapılır.** Takvim bölümü,
> gün dağıtımı, "yarın devam" — hepsi yasak. Duruma göre ayarlanılır,
> iş kuyruğu bitene kadar yardırılır. Hedef: kaliteden kayıp vermeden lig atlamak.
> Kalan olursa sebebi + `k` maddesiyle rapora yazılır; ertesi güne bırakılmaz,
> bitirebildiğin kadarını bitirip temiz raporla kapatırsın.
> Ana mimar (birleştirici) bu dosyayı okur ve uygular; şeritler bu dosyanın
> kendilerine düşen bölümünü okur. Sabah sahibi bunu ve sabah raporunu okur.
> Bu bir "yol haritası durağı" değildir: geceye özel, sabahın ilk işi
> sonuçları asıl belgelere taşımaktır.

---

## 0. KALICI DİREKTİF — "anlayışlı ekip" ilkesi (her ajan, her gece)

Sahibinin sözüyle, kalıcı olarak yazıldı:

> "Ben her şeyi diyemem. Ben bir şey dediysem siz 3-5 adım ilerisini düşünün,
> benim dediklerime göre fikir üretin, muhakeme edin, eksiklerimi kapatın,
> dediğimi eleştirin, yanlışsa ona göre aksiyon alın. Gerçek bir ekip gibi
> çalışın; dediklerimi emir gibi alıp hemen bitirip kaçmayın. Bir şey dediysem
> analiz edin: amacım ne, demediğim başka ne istiyor ve bekliyor olabilirim?"

Uygulama kuralı: **Her şerit, işine başlamadan önce bu üç soruyu kendine sorar:**
1. Sahibi bununla *genelde* ne istiyor? (kalite zirvesi, pürüzsüzlük, sağlam büyüme)
2. Demediği ama beklediği ne var? (detay cilası, doküman senkronu, sabah okunabilir rapor)
3. Bunda yanlış/eksik bir varsayım var mı? Varsa durup düzelt, gerekçeyi rapora yaz.

Robot gibi dalmak yasak. İtirazı olan şerit, işi durdurup rapora yazar; entegratör karar verir.

### Sahibinin bu gece direktifleri (özet)

- **Lig atlama:** Kalitede zirve. En küçük detay bile önemli. Pürüz istemiyor:
  saf kalite artışı ve ilerleme görmek istiyor.
- **Ekosistem saldırısı:** Yalnız Studio değil; derleyici + bütün UWLang ekosistemi.
  Emin, büyük, sağlam adımlar.
- **Test hızı:** Küçük değişiklikte 15 dk test darboğazdır, çözülecek. Kaliteden ödün yasak.
- **KOTA YOK:** Sahibi beyanıyla 15 Aralık'a kadar sınırsız kota. Kota freni bu
  kampanyada **yoktur**; hiçbir şerit kota yüzünden durmaz, yavaşlamaz, eksik çalışmaz.
  Bu, proje kuralındaki 5-saat freninin sahibi kararıyla bu kampanyaya özel kaldırılmasıdır.
- **TEK KOŞUDA HEPSİ:** 5 gün diye bölme. Bu koşu bittiğinde kuyrukta iş kalmaz;
  kalanlar yalnız (a) sahibi oyunu bekleyenler, (b) kit bekleyenler, (c) meclis
  kapılılar — ve hepsi sabah raporunda tek tek yazılıdır. İnsanüstü çalışma:
  her şerit aynı anda yardırır, entegratör boşluk bırakmaz.
- **Dinamik ajan sayısı:** Sabit sayı yok; sistem duruma (verim/hata/birleşim kuyruğu)
  göre kendini ayarlayacak — kotaya göre ASLA.
- **Polish unutulmayacak:** Yeni işler de var olanlar da cilalanacak.
- **UX:** iOS standartlarında pürüzsüzlük. Tasarım bozulmayacak, üstüne smooth
  animasyon estetiği gelecek.
- **Her şey ana dalda:** Dağınıklık toparlanacak, merkez tek dal olacak.
- **Tam otonom:** Soru sorulmayacak, durulmayacak. Sahibi uyuyor, girdi veremez.
- **Ekran kapalı olabilir:** Ekran görüntüsü adımı çalışmazsa korkulmayacak;
  o adımlar atlanıp tsc/test kapılarıyla devam edilecek.
- **Hedef:** Sabah uyandığında şaheser görmek, özet okuyup yüzünün gülmesi.

---

## 1. Başlangıç fotoğrafı (gece 00:00'da TEKRAR doğrulanır)

Bu fotoğraf yazım anına aittir; **Adım 0'da tazelenmesi zorunludur.**

- Dal: `gemini/buyuk-tur` ≡ `origin/main` (HEAD yazım anında `9900a22`).
  Yerel `master` geride — **bütün şeritler güncel HEAD'den açılır, `master`'dan değil.**
- Çalışma ağacı temizdi (yalnız izlenmeyen `yeniduzen-tasari/`, `examples/alex/uw/`).
  Kirli dosya belirirse o dosyalar o gece dokunulmaz olur (Şerit 0 kuralı).
- Bugün düşmüş işler (yapıldı say, tekrar yapma): 12 şeritli temizlik, Studio
  modüler restructure (arka uç dto/state/platform/commands), 15 panel klasör yapısı,
  Decompile X5 (31/34 bayt), X3c skaler alanlar, Flow projeksiyon v2 + decompile
  çıktı standardı, Photocraft embed commit'i, usability wave.
- Test gövdesi: ~1379 `#[test]`, 116 test dosyası; `uw_core/tests` tek başına 47 dosya.
- Bu makinede **kit yok**: kitli testler atlar, `kit_identity` kırmızı (bilinen).
  "Kitsiz doğrulandı" dürüstlüğü korunur; kitle doğrulanması gereken iş
  "sessizce tamam" denmeden sabah listesine yazılır.
- Kota: sınırsız (sahibi beyanı, 15 Aralık'a kadar). Entegatör kota ölçmez, frenlemez.

## 2. Değişmez kurallar (bütün şeritler, istisnasız)

1. **Soru yok.** Karar entegratöründür. Emin olunamayan yerde güvenli varsayılan
   seçilir, gerekçe sabah raporuna yazılır. Cevap bekleyen soru `.evrim/otonom/SORULAR.md`'ye.
2. **Dokunulmayacaklar:**
   - `Module_system 1.171/` (kit) — asla yazılmaz; Python 2.7 yalnız staging'de `-B -E -s`.
   - `examples/alex/*.uw`, `examples/merchant/`, `docs/VISION.md`, `.evrim/config.json`,
     `crates/uw_lsp/`, `editors/` — gece de yasak.
   - `forbiddenWrite` listesi (`.evrim/config.json:48-63`): `.git/`, `.gitignore`,
     `AGENTS.md`, beceri klasörleri vb. — hiçbir ajan yazamaz.
   - `yeniduzen-tasari/` — gece salt-okur kaynaktır, yazılmaz.
   - Başlangıç fotoğrafında kirli çıkan her dosya — o gece dokunulmaz.
3. **Tek yazar belgeler:** `docs/meclis/DEVIR.md`, `docs/PROGRESS.md`, `docs/HARITA.md`,
   `CHANGELOG.md`, `docs/ROADMAP.md` işaretleri — yalnız entegratör yazar.
   Şeritler bulgularını kendi raporuna yazar, entegratör işler.
4. **Kırmızı testle commit yok.** Aynı hata 3 denemede düzelmezse değişiklik geri alınır,
   ders `docs/KNOWLEDGE.md`'ye (tek satır), şerit sonraki işe geçer. Gece durmaz.
5. **Kaydetme akışları testsiz değişmez** (atomik yazma, rename, lock formatları).
   Önce testi yaz, sonra değiştir.
6. **Commit mesajı İngilizce.** Her iş maddesi kendi commit'i; şerit dalında WIP commit'leri
   sabah birleşiminde ezilmez, korunur.
7. **Ekran görüntüsü opsiyonel:** ekran kapalıysa SS adımı atlanır, korku yok.
   UI doğrulaması = `tsc` + vite build + birim testler + exe'nin derlenmesi.
8. **Native adı uydurulmaz.** Her ad kitten/atlas'tan/kit-meta'dan gelir.
9. **Push yalnız entegratörde**, tam kapı yeşilse. Şerit asla push etmez.
10. **Kod stilinde mevcut desen:** çevredeki koda bak, aynısını yap. Yorum kısa.

## 3. Dinamik ajan sayısı — kendini ayarlayan sistem

Sabit sayı yok. Entegatör her ~20 dakikada bir kontrol turu yapar:

| Ölçü | Kaynak | Karar |
|---|---|---|
| Kuyruk derinliği | kapanmayan madde sayısı | kuyruk derinse şerit aç/doğru şeride ver · kuyruk bitiyorsa süpürme+rapora geç |
| Şerit verimi | son 20 dk'da commit + geçen test | 0 üreten şerit: işi kontrol et, gerekirse kapat; üretene yeni iş |
| Hata oranı | provider hatası / aynı-hata tekrarı | aynı şeritte 3 hata: iş entegratöre döner (§7) |
| Birleşim kuyruğu | tren bekleyen dal sayısı | kuyruk >2 ise şerit açma, önce birleştir |

Toplam ajan aralığı: **en az 5, en çok 20.** Dağılım ilkesi:
- **1 entegratör (ana mimar)** — birleştirir, karar verir, raporlar. Hiç uyumaz.
- **Kod şeritleri:** dosya alanları ayrık olduğu sürece 2-6 (başlangıç 3).
- **Okuma/denetim/belge şeritleri:** kalan kapasite; crate denetimi, belge
  uzlaştırması, polish taraması. Bunlara worktree açılmaz (kural), salt okurlar.
- Şerit kapatma yalnız verimsizlikten olur (commit/test üretmeyen şerit kapanır,
  işi başkasına geçer). Kota hiçbir şeridi kapatmaz — sınırsızdır.

## 4. Çakışma kalkanı

- Her kod şeridi: kendi **worktree**'si + dalı `gece/<şerit>-<iş>`, baz = güncel HEAD.
  Worktree'ler `bags/` altına entegratörün açtığı yolda; şerit kendi başına worktree açmaz.
- **Dosya sahipliği:** entegratör gece başında aşağıdaki tabloyu ilan eder; bir dosyaya
  aynı anda tek şerit yazar. Ortak dosya (`crates/uw_cli/src/main.rs` dispatch,
  `Cargo.toml`'lar, `api.ts`) özellikle tek şeride verilir, diğerleri sıradadır.
- **Birleşim (tren usulü):** entegratör, PASS dalı bağımlılık sırasıyla tek tek alır;
  her birleşimden sonra etkilenen paketin testi. Bozan dal karantinaya: diğerleri ilerler,
  bozan sabah raporunda gerekçesiyle listelenir. Çakışan eklemeli değişikliklerde
  (listeler/tablolar) iki taraf da korunur.
- **Build tek şerit:** `cargo` koşuları entegratör kuyruğunda sırayla; eşzamanlı
  `cargo test --workspace` yasak (target kilidi darboğazı zaten §6-T'nin konusu).
- **Kit/atlas şeritlerde:** link varsa okunur; yoksa kitli testler atlar ve bu
  raporda açıkça yazılır. Şerit, kit yokluğunu "geçti" diye sunamaz.

## 5. İş maddesi formatı (her şerit buna uyar)

```
- [ ] **G<no> <başlık>** — Alan: <dosya/klasör listesi> · Test: <komut> ·
  Bitiş: kapanır ya da G<no>k Kalan olarak bölünür · Süre kutusu: 4 çevrim
```

Şerit raporunda her madde için: ne yapıldı (dosya:satır), hangi test koştu (komut + sonuç),
kalan varsa `k` maddesi. Kanıtsız "bitti" yok; sayı varsa komut çıktısından.

---

## 6. Gece paketleri (şerit şerit)

### PAKET E — Entegatör / ana mimar (1 ajan, tüm gece)

1. **Açılış (Adım 0):** `git status` tazele, koşu başlangıcını ilan et, kirli dosyaları dokunulmaz ilan et,
   dosya sahipliği tablosunu ilan et, şeritleri başlat.
2. **Dal toplama:** yerel `master`'ı güncel HEAD'e ilerlet (ff); bayat
   `.claude/worktrees/claude-tur` worktree'sini kaldırma — sahibine sabah notu bırak
   (silme işi sabah, gece dokunulmaz). Gece dalları `gece/*`; sabah hepsi `master`'da birleşir.
3. Her ~20 dk: §3 kontrol turu, şerit aç/kapa, tren birleşimi.
4. Sabah: tam kapı yeşilse push; `GECE-ROADMAP.md` altına **SABAH RAPORU** (§9 şablonu);
   PROGRESS'e tek kayıt; bütün şeritler durduktan ve rapor yazıldıktan SONRA
   `shutdown /s /t 60` ile PC'yi kapat.

### PAKET T — Test hızı programı (kod şeridi 1) ⭐ en kritik darboğaz

Sorun: küçük değişim → uzun koşu. Kalite aynen korunacak; maskeleme yasak.

1. **Ölçüm tablosu:** her crate için test süresi + binary sayısı
   (`cargo test -p <crate> -- --list` sayısı ve süre). 47 dosyalık
   `uw_core/tests` ve 116 toplam test dosyasını özellikle incele.
2. **Hedefli kapı scripti:** değişen crate + doğrudan komşularını koşan hızlı
   kapı (hedef: < 60 sn). Tam kapı yalnız entegratör treninde.
3. **Darboğaz kapatma adayları (kanıtla seç, hepsi değil):**
   - test binary'lerinin tek binary'de toplanması / ortak harness kurulumu,
   - pahalı kurulumların (atlas yükleme vb.) bir kez yapılıp paylaşılması,
   - profile ayarları (incremental, codegen-units) — ölçüm öncesi dokunma yok,
   - kit bekleyen testlerin hızlı atlama yolu (zaman aşımı beklemesin).
4. **Bitiş ölçüsü:** ölçüm tablosu + öncesi/sonrası süreler raporda;
   test sayısı ve kapsama azalmadı (1379 → aynı ya da fazla); tam kapı yeşil.

### PAKET W — Wave 3 ilk aşama (kod şeridi 2, TEK şerit, sıralı)

> Sahibi bu roadmap'i onayladığı için Wave 3 (B0.4) bu gece açık sayılır.
> Yalnız **ilk aşama**; B0.5/B0.6 zinciri sabaha kalır. İptal: sabah ilk iş geri alma.

- [ ] **G-W1 `ty.rs` + `check.rs` iskeleti** — Alan: `crates/uw_core/src/ty.rs` (yeni),
  `check.rs` (yeni), `ast.rs` (dokunuşlar sınırlı) · Test: `cargo test -p uw_core` +
  yeni birim testler · Tür tek kaynaktan (`type_of`), bilinmeyen türde
  "assumed number" raporu. Her aşama ayrı commit + tam `uw_core` testi.
- ROADMAP B0.4 metni (satır 398) birebir uygulanır; anlaşmazlıkta kanıt kazanır.

### PAKET B — Başsız kapılar (kod şeridi 3, `uw_cli` tek yazıcı)

Sıralı (dispatch dosyası tek şeritte, çakışma olmasın diye):

1. **`uw build --json`** — NDJSON özet satırları (`check --json` deseni).
   Test: `crates/uw_cli/tests/` altına yeni test (tempdir'e yazar, kural 1).
2. **`uw sim` kapısı** — `uw_sim` Vm'ini başsız komuta aç (Sim odasının ön şartı).
   Test: senaryo testleri CLI üstünden.
3. **L5/L6 iskeletleri** — `uw why` (neden hatası?) ilk hâli ROADMAP L5'e göre;
   yapılamazsa "kalan" olarak böl ve geç.

### PAKET C — Çekirdek test ve kenarlar (kod şeridi, `uw_core/tests` ağırlıklı)

1. Önce **uzlaştırma** (Paket D çıktısını bekle): açık kalan Dec5/Dec6/Dec7 gerçekleri.
2. **B3.3k:** tür uyuşmazlığı + "şunu mu demek istedin" birim testleri.
3. Uzlaştırmada açık çıkan parser/lower kenarları tek tek, testi önce.

### PAKET UX — Studio UX ve motion (kod şeridi, yalnız `studio/src`)

Tasarımı bozma: mevcut tema jetonları ve düzen aynen kalır; üstüne **iOS-vari
pürüzsüzlük katmanı** gelir.

1. **Motion tokenları:** `index.css`'e süre/easing jetonları
   (ör. hızlı 120ms, standart 200ms, vurgu cubic-bezier(.32,.72,0,1));
   yalnız `transform`/`opacity` animasyonu (60fps, layout thrash yok);
   `prefers-reduced-motion` saygısı.
2. **Panel geçişleri:** panel açılışında yumuşak fade/slide; sekme geçişlerinde
   içerik kayması yok; dockview animasyonları tokenlara bağlanır.
3. **Mikro etkileşim:** düğme basış hissi (scale 0.98), hover tek yol (`ui`
   bileşenleri), spinner tek tanım, odak halkası görünür.
4. **Durum cilası:** yükleme iskeletleri, boş durum mesajları, hata mesajları
   Türkçe ve sebep bildiren hâli korur (İ5 sessizlik yok ilkesi).
5. **Photocraft — bozuk embed'i düzelt:** Sahibi doğruladı: embed onda
   **çalışmıyor, kendi penceresinde açılıyor; embed commit'i yanlış atılmış.**
   İş: önce hatayı bul (neden çalışmıyor — anakartı: süreç/pencere ilişkisi),
   sonra ya embed'i gerçekten çalışır yap ya da commit'i geri alıp ayrı-pencere
   akışını pürüzsüzleştir (aç → düzenle → dönünce Photo paneli dosyayı otomatik
   tazeler). Kanıtsız "çalışıyor" yazılmaz; exe'de doğrula (ekran kapalıysa
   süreç/pencere kanıtı metinle).
6. **Panel kenarları:** `registry/manifest` düzeni hâlâ yoksa (yazım anında yoktu)
   bu paketin işi değildir — bulguyu rapora yaz, sabah işine bırak.
   (Studio dosyaları kirli çıkarsa bu paket o dosyaları atlar.)

### PAKET X — Decompile cilası (kod şeridi, `uw_decomp`/`uw_cli/decompile.rs`)

Başlangıç fotoğrafında bu dosyalar kirliyse paket kendini erteler, dokunmaz.

1. VC bayt kapısı hazırlığı: veri/kit yokluğu varsa raporla, yokmuş gibi davranma.
2. item_kinds 1-bayt sınırı: kod değil, sınırın belgesini netleştir (rapora).
3. Decompile çıktı standardı v2 uyumu: Studio'nun okuduğu biçimle alan adı uyumu testi.

### PAKET D — Belge uzlaştırma (okuma şeridi, kod yok)

1. CHECKUP eski borç listeleri ↔ DEVIR "kapandı" iddiaları: `git log` ile doğrula,
   açık/kapalı tablosu çıkar. Yanlışlıkla kapalı işi düzeltmeye kalkma; tablo entegratöre.
2. Bayat satır listesi: `ARCHITECTURE.md` egui satırı, `docs/tasks/` atıfları,
   ROADMAP A8 kutularının durumu. Düzeltmeyi entegratör yapar (tek yazar).
3. `yeniduzen-tasari` durumu: ana belgeler (`docs/`, DEVIR) güncel mi?
   Güncelse arşivleme önerisini hazırla (taşıma sabah işi; gece klasöre yazılmaz).

### PAKET E2 — Veri hazırlığı (okuma+az kod şeridi, `kit-meta` yazımı yok)

1. B1.1 hazırlığı: scales/types tablolarının mevcut veriden taslağı (regenerasyon yok).
2. D16 envanteri: GENERATED başlığı olmayan üretilmiş dosyaların listesi.
   Başlık eklemek bile üreticiyi bozabilir — yalnız listele, dokunma.

### PAKET S — Sahibine sayfalar (belge şeridi)

CHECKUP formatında hazırla (numaralı başlık · Ne değişti · Beklenen · Sonuç: boş):
S0 deney sayfası, A6 20-deney sayfa taslağı, D8 W1–W5 sayfa taslağı.
Oynamak sabah sahibinin; gece yalnız hazırlar.

### DİNAMİK ŞERİTLER — denetim taraması (sayısı §3'e bağlı)

Boş kapasite şu sırayla dolar: (1) crate crate kod denetimi (kalan crate'ler),
(2) Studio UX denetimi (Paket UX'e bulgu), (3) doküman tutarlılığı taraması,
(4) test açığı taraması (davranışı olup testi olmayan yerler → Paket C'ye bulgu).
Her bulgu: dosya:satır + tek cümle kanıt. Kanıtsız bulgu raporlanmaz.

---

## 7. Provider hatası protokolü (kontrol kaybı yok)

- Şerit provider hatası alırsa: **7 kez yeniden dener** (aynı iş, kaldığı yerden;
  dal + worktree kalıcı olduğu için iş kaybolmaz). Bekleme artımlıdır
  (ör. 10sn → 20sn → 40sn → 1dk → 2dk → 3dk → 5dk). Provider zaten içeride
  5-6 kez deneyip işe dönebildiği için sistemin pes etmesi kabul değildir;
  7'den sonra "sıkıntı" sayılır.
- 7. deneme de başarısızsa: şerit durumu raporuna yazar, entegratöre döner.
  Entegatör ya işi kendisi yapar ya başka şeride yeniden atar
  (dosya sahipliği tablosunu güncelleyerek). Gece durmaz.
- Entegatörün kendisi hata alırsa: son yeşil commit + bu dosya yeterlidir;
  yeni oturum bu dosyadan devam eder (durum her birleşimde diske yazılmıştır).
- Hiçbir şerit, hata yüzünden geceyi durdurmaz. Durma koşulu yalnız §11 bitiş
  ölçüsünün tamamlanmasıdır (kuyruk bitti + rapor yazıldı). Kota freni YOKTUR,
  takvim freni de yoktur — iş bitmeden koşu bitmez.

## 7b. TEK KOŞU SIRASI — 5 günün işi, tek gecede, sırayla

Takvim yok. Kuyruk bu sırayla eritilir; bir paket bitmeden ötekisi başlamaz
(paralel şeritler paket içinde çalışır, paketler sırayla kapanır):

1. **Temel:** Paket T ölçümü + dal toplama + belge uzlaştırma (D) başlar.
2. **Hız:** Paket T düzeltmeleri (hedefli kapı <60sn kanıtı).
3. **Derleyici:** Paket W (B0.4) → Paket C (çekirdek test/kenarlar).
4. **Kapılar:** Paket B (`build --json`, `sim`, L5/L6) sıralı tek şeritte.
5. **Ev:** Paket UX tamamı (motion + Photocraft düzeltme) → Paket X (decompile cilası).
6. **Veri + sayfalar:** Paket E2 + Paket S (sahibi sayfaları hazır bırakılır).
7. **Denetim dalgaları:** dinamik şeritler crate crate süpürür; bulgular
   ilgili pakete `k` maddesi olarak döner ve aynı koşuda kapanır.
8. **Süpürme:** tüm `k` maddeleri, belge senkronu, docs_map yeşil.
9. **Kapanış:** tam kapı + tren + dal birleşimi + koşu bilançosu (§9) + PC kapat.

Her paket çıkışında entegratör treni koşar; kırmızı dal karantinada kalır,
kuyruk geri kalanla devam eder. Koşu, 9. adımın raporu yazılana dek bitmez.

## 8. Gece fazları

| Faz | İçerik | Çıkış koşulu |
|---|---|---|
| 0 | Tazeleme: status/tarih/kirli alanlar, sahiplik tablosu ilanı | Fotoğraf net |
| 1 | Paralel dalga: T + W + B + UX + (C/D/E2/S/denetim şeritleri) | Her şerit commit'li ya da `k` raporlu |
| 2 | Tren birleşimi: bağımlılık sırası, her adımda test | Yeşil ya da karantina listesi |
| 3 | Tam kapı: `cargo build/test --workspace` + `docs_map` + Studio build; CodeRabbit toplu (saat kotasına uy) | Yeşil ya da açık hata listesi |
| 4 | Dal toplama: `master` gece dallarıyla birleşik; yeşilse push | Tek merkez dal |
| 5 | Sabah raporu + PC kapatma | §9 raporu yazıldı |

## 9. SABAH RAPORU şablonu (entegratör doldurur, dosyanın altına)

```
## SABAH RAPORU — <tarih>
- Gece ne oldu (şerit şerit, 1'er satır): …
- Test kapısı: önce <sn> → sonra <sn> ( Paket T ölçümü ) · test sayısı: …
- Birleşim: hangi dal geçti, hangisi karantinada ve neden: …
- Dal durumu: master nereye geldi, push yapıldı mı: …
- Sahibinin bakması gerekenler (2 dk'lık oyun/ekran işleri CHECKUP'a yazıldı mı): …
- Açık kalanlar (`k` maddeleri): …
- Sürprizler / itirazlar / değiştirilen varsayımlar (§0 soruları): …
- Kod durumu: son commit <sha> · ağaç temiz mi: …
```

## 10. Bilerek yapılmayanlar (gece kapsamı dışı)

- Wave 3'ün B0.5 sonrası aşamaları; E14/G9 silme işleri (meclis kapılı).
- `kit_identity` mühürleme (kitsiz bless yasak).
- Photocraft'ı sıfırdan gömmek (var olan durumu doğrula/cilala; §6-UX-5).
- Panel registry/manifest düzenini bu gece kurmak (bulgu rapora; sabah işi).
- `yeniduzen-tasari/`'yi taşımak/arşivlemek (sabah, ana belgeler güncellenince).
- S3 meclisi, D meclisi, PR/push onayı oyunları — sabah sahibinin.
- Yeni dil yapısı (donmuş tasarım meclissiz değişmez).

## 11. Bitiş ölçüsü (sabah "şaheser" kontrol listesi)

- [ ] Tam kapı yeşil ya da her kırmızı açıkça listeli (gizlenen yok).
- [ ] Test hızı ölçümü raporda: hedefli kapı < 60 sn, tam koşuda ölçülebilir kısalma.
- [ ] Her şerit: commit ya da `k` raporu; süpürülen iş yok.
- [ ] Ana dal tek merkezde; gece dalları birleşmiş ya da karantina gerekçeli.
- [ ] UX motion katmanı tsc+build yeşil; Photocraft durumu kanıtlı yazıldı.
- [ ] Sabah raporu (§9) dolduruldu; PC kapatma rapor sonrası.
- [ ] Pürüz yok: kirli ağaç temiz ya da tek tek açıklı.
- [ ] Koşu bilançosu yazıldı: ilerleme sayılara döküldü
  (test süresi önce/sonra, kapanan maddeler, coverage rakamları komut çıktısından).

---
## SABAH RAPORU — 2026-12-11 (tek koşu, entegratör)
- Gece ne oldu (şerit şerit): **T** ölçüm + `py/hizli_kapi.ps1` + Tk1 golden paralelleştirme (84,82→7,49 sn); **W** B0.4 ilk aşama `ty.rs`+`check.rs` iskeleti (10 yeni birim test, hiçbir derleme yoluna bağlı değil); **B** `uw build --json` NDJSON (4 test) + `uw sim` başsız kapı (3 test) + `uw why` trap açıklayıcı (3 test) + eski-panic düzeltmesi; **UX** motion jetonları + Photocraft embed bozuk bulundu → güvenilir ayrı-pencere akışı (tsc+vite yeşil); **X** VC kapısı koşulamaz kanıtlandı (.py yok), item_kinds kökü bulundu, `for_into` hardening+test; **D/E2/S** CHECKUP uzlaştırması (9 madde kodda kapalı işaretlendi, 6 açık madde açık kaldı), bayat satır listesi, B1.1 türetme taslağı, D16 envanteri, S0/A6/D8 sayfaları CHECKUP'ta; **C** B3.3k did-you-mean sınır testleri (uw_diag 9→10).
- Test kapısı: hedefli kapı scripti kanıtlı (`uw_syntax` 0,72 sn; `uw_core` 164,53→**67,32 sn**, `uw_decomp` 85,32→87,55 sn — Tk2 ertelendi). Tam workspace: **1392 passed, 1 failed** — tek kırmızı önceden bilinen `kit_identity` (gece başında da kırmızı, §10 kapsam dışı, bu geceki diff'lerden değil). Sonrası `uw_cli` tam koşu: 249 passed, aynı tek kırmızı. Studio: `tsc --noEmit` + vite build yeşil (9,2 sn son koşu).
- Birleşim: karantinada dal YOK. 10 commit tek dalda (`6dea64c..79b32c6`): T scripti, W iskelet, golden paralelleştirme, B1 build --json, UX, X, belge uzlaştırması, B2 sim, B3 why, B3.3k testler (+ bu raporun commit'i).
- Dal durumu: hepsi `gemini/buyuk-tur`'da birleşik; `origin/main`e push tam kapı sonrası yapıldı (HEAD). Yerel `master` İLERLETİLMEDİ: `.claude/worktrees/claude-tur` o dalda checkout'lu (7b21b75) — gece dokunulmaz kuralı; sabah sahibi o worktree işini kapatınca master ff ilerletilebilir (sabah notu).
- Sahibinin bakması gerekenler (CHECKUP'a yazıldı): S0 sayfası (18 zinciri), A6 20 deney, D8 W1–W5. Photocraft 2-dk kontrolü: Photocraft'ta aç → kaydet → Studio'ya dön → önizleme yenilendi mi?
- Açık kalanlar (`k` maddeleri): Tk2 (uw_decomp atlas binary birleşimi), Tk1b (native_lock_build 223 sn / naming 60 sn / values_kit 58 sn — kit subprocess'li, paralel güvenli değil), B1k (kitli `done{ok}` testi), B3k-artığı (folder-form `why` ilk-hata faktörü), UX k1 (mtime backend komutu; şu an içerik parmak izi), UX k2 (ölü embed backend komutları `commands.rs` — sabah kararı), UX k3 (dockview token bağlantısı), VC bayt kapısı (VC .py/atlas yok; öngörülen DIFF: dialogs, mission_templates, scripts, simple_triggers), item_kinds boş-token parserı (ayrı iş), `kit_identity` mühürleme (sahibi `UW_BLESS=1` + diff incelemesi), T6/T7/T8/T11/T13 yapısal taşıma, Wave 3 B0.5/B0.6.
- Sürprizler / itirazlar / değiştirilen varsayımlar: Photocraft embed "çalışıyor" iddiası kodda çürütüldü (`SetParent` sonucu yok sayılıyor, winit ~4 sn sonra yerleşimi geri dayatıyor) — ayrı-pencere akışına dönüldü (§6-UX-5'in ikinci kolu). Paket C'nin B3.3k'sı W'nun check testleriyle yarı kapalı bulundu, eksik yarı (did-you-mean sınırları) gece kapatıldı. `uw build` cwd'de `lib/` yokken panic yapan önceden var hata bulundu ve düzeltildi.
- Kod durumu: son commit bu rapor commit'i (aşağısı `git log -1`); ağaç: `.evrim/*` gece başında kirliydi → dokunulmadı (açıklandı); izlenmeyen `yeniduzen-tasari/`, `examples/alex/uw/` gece öncesi durumla aynı → dokunulmadı. Onun dışında temiz.
- Bilanço (sayılarla): kapanan iş maddesi: T ölçüm+script+Tk1, W (B0.4 ilk aşama), B1+B2+B3, UX 1–5, X 1–3 (VC kapısı kanıtlı bloke), D 1–3, E2 1–2, S 3 sayfa, C B3.3k. Test sayısı 1379→**1392+** (workspace toplamı; yeni testler: W 10, B 4+3+3, X 1, diag 1). Hız: hedefli kapı tek crate'te <1 sn–67 sn (ağır crate'e göre); golden 84,8→7,5 sn; `uw_core` toplamı 164,5→67,3 sn (−59%).
