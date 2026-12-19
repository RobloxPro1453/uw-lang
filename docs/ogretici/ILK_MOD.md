# Studio ile ilk mod — sıfırdan adım adım

> **Ne öğretir:** UW Studio ile bir UW modunu açmayı, küçük bir değişiklik yapmayı, hataları bulup düzeltmeyi, tablo kaydı düzenlemeyi, derleyip Warband'da çalıştırmayı. Kod bilgisi gerekmez; her adımda **ne yapılacak**, **nerede**, **beklenen sonuç**, **ekran görüntüsü yeri** ve **ipucu** vardır.
> **Süre:** ~20–30 dakika (ilk derleme kiti indirip hazırladığı için daha uzun sürebilir).
> **Durum (2026-12-19):** Etiketler ve mesajlar çalışma ağacındaki koddan alındı; komut çıktıları `target/debug/uw.exe` (uw 0.3.1) ile doğrulandı. Studio penceresi bu belge yazılırken açılmadı: ekran görüntüsü yerleri birer **tarif**tir. Oyun içi adım sahibinin oyunda denemesini bekler (bkz. §12).

## 0. Kısa yol haritası

| # | Ne yapılır | Nerede | Sonuç |
|---|---|---|---|
| 1 | Kur ve başlat | `uw-studio.exe` ya da `uw studio` | Başlangıç ekranı |
| 2 | Örneğin kopyasını aç | `examples\merchant` → `C:\UW\ilk_mod` | Gezgin'de proje dosyaları |
| 3 | Mesajı değiştir | Editör, `main.uw` | `Ctrl+S`, kaydedildi |
| 4 | Hata bul ve düzelt | Kontrol Et + Sorunlar | "Kontrol temiz görünüyor" |
| 5 | Kayıt düzenle | Tablo Editörü, `party.guild_caravan` | `features/caravan.uw` güncellenir |
| 6 | Komut paleti ve kısayol | `Ctrl+K`, `Ctrl+P` | Ara, aç, kısayolu değiştir |
| 7 | Derle ve kur | Derle (`Ctrl+Shift+B`) | Konsol: `[4/4] Kurulum ...` |
| 8 | Oyna | Oyna paneli + Warband başlatıcısı | Yeni Oyun'da kendi mesajın |
| 9 | Takılınca | Sık hatalar tablosu (§10) | Çözüm |
| 10 | Devam et | Sonraki adımlar (§11) | Dil dersleri, atölyeler |

---

## 1. Başlamadan önce: güvenlik ve hazırlık

- **Gerekenler:** Windows 10/11, Mount & Blade: Warband 1.174 ve UW (aşağıda §2). Warband'ın `Modules\Native\module.ini` dosyası yerinde olmalı.
- **UW neye dokunur?** Derleme, modu `<Warband>\Modules\<ad>` klasörüne kurar: önce `Modules\Native`'in bir kopyasını alır, üstüne kendi ürettiği dosyaları yazar. **Native klasörüne dokunmaz.** Yalnız kendi kurduğu (içinde `.uw-mod` işareti olan) mod klasörünün yerine yeni sürümü koyar; `Native` adlı klasörün veya el yapımı başka bir klasörün üstüne yazmayı reddeder (`crates/uw_cli/src/build.rs:1270-1324`).
- **Yedek al:** Oyun kayıtlarınızı (Belgeler altındaki `Mount&Blade Warband Savegames` klasörü) yedekleyin. README, 0.3.1 ön sürümü için "üretim kayıtlarının yedeğini tutun" der. Kendi mod klasörlerinizin yedeği de iyi olur.
- **Kit salt okunurdur:** `Module_system 1.171` klasörü yalnız okunur; Studio oraya yazmayı reddeder (`refusing to write inside the Module System kit folder: <yol>`).
- **Örneği olduğu gibi bırak:** `examples\merchant` (amiral gemisi tüccarlık modu "Kalradya: Mürekkep Yolu") klasörünü kopyalayıp kendi klasörümüzde çalışacağız. PowerShell'de:

  ```powershell
  New-Item -ItemType Directory -Force C:\UW | Out-Null
  Copy-Item -Recurse examples\merchant C:\UW\ilk_mod
  ```

  (Dosya Gezgini'nde kopyala-yapıştır da olur.)
- **Klasör adı = mod adı:** UW mod adını klasör adından üretir: küçük harfe çevirir, ASCII harf/rakam olmayan her karakteri `_` yapar (`crates/uw_cli/src/core_build.rs:497-501`). Bu yüzden klasöre yalnız ASCII harf, rakam, alt çizgi koyun: `ilk_mod` → Warband'da mod adı `ilk_mod`. "İlk Mod" gibi adlar `_lk_mod` olur; kullanmayın.
- **Neden kopya?** Derleme, proje klasöründeki kilit dosyalarını (`slots.lock`, `flows.lock`, `variables.lock`, `quick_strings.lock`, `native.lock`, `base.lock`) günceller; Tablo Editörü'nde kaydetmek `.uw` dosyasının kendisini değiştirir.

---

## 2. Kurulum ve ilk açılış

### 2.1 Kurulu paketle (çoğu kullanıcı)

1. GitHub Releases sayfasından `uw-v0.3.1-setup.exe` dosyasını indirip çalıştırın. Yönetici izni istemez; `uw.exe`, `uw-studio.exe` ve taşınabilir Python 2.7 `%LOCALAPPDATA%\UW\bin` altına kurulur, `uw` kullanıcı PATH'ine eklenir, Başlangıç Menüsü ve masaüstü kısayolları oluşur (README "Windows Installer").
2. **UW Studio** kısayoluna çift tıklayın. Terminalden açmak isterseniz: `uw studio` (belirli bir klasörle açmak için `uw studio C:\UW\ilk_mod`).
3. `uw studio` komutu `error: uw-studio.exe bulunamadı.` derse ya da Studio `uw`'yi bulamazsa: Studio'yu açıp **Ayarlar** (`Ctrl+,`) → **UW Ekosistemi & Güncelleme** bölümündeki **PATH'e Kur / Eşitle (uw + uw studio)** düğmesine basın (`SettingsDialog.tsx:342`).

### 2.2 Kaynaktan geliştirecekseniz

- Gereksinimler: Rust (stable) ve Node.js. `cargo build -p uw_cli` (ya da `cargo install --path crates/uw_cli`); ardından `studio` klasöründe `npm install` ve `npm run tauri dev` (`studio/package.json:6-11`). Ağır `cargo build --workspace` / release derlemesi bu öğreticinin adımı değildir.
- Studio `uw`'yi şu sırayla arar: `UW_EXE` ortam değişkeni → Studio'nun yanı → (yalnız `target/` içinden çalışan geliştirme Studio'sunda) deponun `target\debug` / `target\release` klasörü → `%LOCALAPPDATA%\UW\bin` → PATH (`studio/src-tauri/src/platform.rs:30-119`).

### İlk derlemede otomatik kurulum

UW, ilk derlemede TaleWorlds'ın resmî Module System 1.171 paketini (1,3 MB) indirir, SHA-256'sını doğrular, `%LOCALAPPDATA%\uw` altına açar ve `atlas.json` üretir (`crates/uw_cli/src/setup.rs:1-20`). İnternet gerekir; bu iş bir kez olur. İsterseniz önceden elle `uw setup` çalıştırabilirsiniz.

> **[EKRAN GÖRÜNTÜSÜ YERİ 1:** UW Studio Başlangıç ekranı. Üst çubuk: solda logo + "UW Studio" ve beş menü (**Dosya, Kod, Mod, Çalıştır, Ayarlar**); ortada "Komut veya araç ara…" kutusu; sağda pencere düğmeleri. Ortada büyük "UW Studio" başlığı ve sürüm numarası; altında mavi **Klasör Aç…** ve **Yeni Proje** düğmeleri. Sol sütunda "Son Projeler" (ya da "Henüz açılmış bir proje yok…"), sağ sütunda "Araçlar": Harita Editörü, Tablo Editörü, 3B Model (BRF), Çeviri, Sözlük (Atlas), UW Akademi. En altta "Tüm komut ve araçlara hızlı erişim için Ctrl+K".**]**

**Sıfırdan boş proje (isteğe bağlı):** Başlangıç ekranında **Yeni Proje** → ad (ör. `yeni-mod`) → **Konum Seç ve Oluştur**. Bu, `base = "empty"` (Native tabloları olmayan boş taban) iskeletini açar: `uw.toml`, `main.uw`, `features/` (`studio/src/panels/welcome/index.tsx:14-22, 114-153`). Bu öğretici Native üstüne çalışan `examples/merchant` kopyasıyla ilerler.

---

## 3. Projeyi aç ve tanı

1. Başlangıç ekranında **Klasör Aç…** düğmesine basın (ya da menü **Dosya → Klasör Aç…**) ve `C:\UW\ilk_mod` klasörünü seçin.
2. **Beklenen sonuç:** Solda **GEZGİN** açılır. İçinde `main.uw`, `README.md`, `HIKAYE.md`, `features/` klasörü ve kilit dosyaları (`base.lock`, `flows.lock`, `native.lock`, `quick_strings.lock`, `slots.lock`, `variables.lock`) görünür. `features` klasörünü açınca `trading.uw`, `caravan.uw`, `story.uw` çıkar. Durum çubuğunun solunda `ilk_mod · UW` yazar (`StatusBar.tsx:67-74, 114-118`). **Konsol**'da `Klasör açıldı (UW projesi): C:\...\ilk_mod` satırı düşer (`store.tsx:994-995`).

> **[EKRAN GÖRÜNTÜSÜ YERİ 2:** Proje açılmış Studio. En solda 44px'lik dikey araç çubuğu (Gezgin; Tablo, Karakter, Diyalog, Harita; 3B, Varlık, Oyna; "Diğer araçlar" ızgarası; altta Sorunlar ve Konsol). Yanında GEZGİN ağacı: `main.uw`, `README.md`, `HIKAYE.md`, `features/`, `*.lock` dosyaları. Ortada "Başlangıç" sekmesi. Üst çubuktaki arama kutusunda `ilk_mod` yazıyor; sağda daire-içi-tik (kontrol), çekiç (derle), oynat (oyna) simgeleri belirmiş. Alt durum çubuğu: solda "ilk_mod · UW", sağda "Geri Al", "Yinele", "Sorunlar", "Konsol", tema adı (ör. "Koyu").**]**

- **İpucu:** Son açtığınız klasör hatırlanır; sonraki açılışta Studio doğrudan onunla açılır (`App.tsx:382-393`). Başlangıç ekranına dönmek için sol üstteki logoya tıklayın. `Ctrl+B` Gezgin'i açar/kapatır.

**Studio'da ne nerede? (30 saniyelik tur)**

- **Üst çubuk:** logo (Başlangıç), menüler **Dosya · Kod · Mod · Çalıştır · Ayarlar**, ortada komut arama kutusu (tıkla = komut paleti), sağda hızlı simgeler: **Kontrol et**, **Derle**, **Oyna**, Gezgin aç/kapat, alt panel, pencere düğmeleri (`TitleBar.tsx:354-442, 632-702`).
- **Sol dikey çubuk:** Gezgin (`Ctrl+B`); **Tablo Editörü**, **Karakter Stüdyosu**, **Diyalog Grafı**, **Harita Editörü**; **3B Model**, **Varlıklar**, **Oyna**; **Diğer araçlar** (Sahne/Prop, Çeviri, Varlık Denetimi, Fotoğraf, Watch, Simülasyon, Paketleme, Referanslar, Atlas, Flow, Forge, Decompile, Ekip, Akademi, Kapsam); altta **Sorunlar** (sorun sayısı rozeti) ve **Konsol** (`ActivityBar.tsx:319-385`; `lib/panels.ts:116-436`).
- **Alt durum çubuğu:** solda klasör adı ve mod (`UW`), çalışan iş; sağda **Geri Al / Yinele**, kaydedilmemiş ortak geçmiş varsa `● Değişti`, `Sorunlar (N hata, N uyarı)` ya da `Sorun yok`, `Konsol`, tema (`StatusBar.tsx:141-253`).
- **`main.uw` ne?** Modun giriş dosyası: `import trading`, `import caravan`, `import story` ile üç özellik dosyasını çağırır. `on game.start { ... }` bloğu yeni oyun başlarken çalışır (başlangıç parası, eşyalar, karşılama mesajı). `features/caravan.uw` ise kendi kayıtlarını (`new party guild_caravan`, `new troop caravan_leader`) ve kervan mantığını barındırır.

---

## 4. İlk değişikliğin: editörde mesajı değiştir

- **Ne yapılacak:** `main.uw` dosyasını açıp oyun başında çıkan karşılama mesajını değiştir.
- **Nerede:** Gezgin'de `main.uw` satırına bir kez tıkla; **Editör** sekmesi açılır. `on game.start { ... }` bloğundaki şu satırı bul (şu anki dosyada 24. satır):

  ```uw
  display.message("Praven'in arka sokaklarında bir hesap defteri ve 140 dinar: tüccarlık bazen bundan ibaret başlar.")
  ```

  Tırnak içini sil, kendi mesajını yaz:

  ```uw
  display.message("İlk modum çalıştı: Praven'de bir hesap defteri ve 140 dinar.")
  ```

- **Kaydet:** `Ctrl+S`. Sekme başlığındaki turuncu nokta (araç ipucu "Kaydedilmemiş değişiklikler") kaybolur; Konsol'a `Kaydedildi: C:\UW\ilk_mod\main.uw` düşer (`panels/editor/index.tsx:603-607`).
- **Beklenen sonuç:** Dosya diskte yeni metinle durur; açık dosyada "kaydedilmemiş" işareti kalmaz.

> **[EKRAN GÖRÜNTÜSÜ YERİ 3:** Editör açık: üstte `main.uw` sekmesi, altında yol kırıntısı ve sağda satır kaydırma simgesi. Monaco editöründe renkli UW kodu; 24. satırdaki `display.message(...)` metni değiştirilmiş; dosya adının yanındaki turuncu "kaydedilmemiş" noktası yok. Altta Konsol'da `Kaydedildi: C:\UW\ilk_mod\main.uw` satırı.**]**

- **İpucu:** Metin içinde Türkçe karakter (ı, ş, ğ, ü, ö, ç, İ) kullanabilirsin; `uw check` bunu kabul eder (bu belge yazılırken `display.message("Merhaba Türkçe")` için `ok: no errors` alındı). Değişken adları ve anahtar kelimeler ise ASCII İngilizce kalmalı.
- **İpucu (dış değişiklik koruması):** Dosya Studio dışında bir araçla değiştirilmişse kaydetmeye çalışınca editörün altında sarı bir şerit çıkar: "Bu dosya dışarıdan değişti." Konsol'a `Kaydetme durduruldu: “main.uw” dosyası dışarıdan değişti — önce dosyayı yeniden yükleyin, bildirimi kaldırın ya da üzerine yazmayı bilinçli seçin.` yazılır. Şeritteki **Yeniden yükle** (diskteki yeni hali al), **Kaldır** ya da bilinçliysen **Üzerine yaz** düğmesini seç (`panels/editor/index.tsx:563-580, 1216-1303`).
- **İsteğe bağlı ikinci alıştırma:** Aynı bloktaki `player.add_gold(140)` satırını `player.add_gold(250)` yapıp kaydet; yeni oyunda başlangıç paran 140 yerine 250 dinar olur (oyunda doğrulanmadı).

---

## 5. Hata bulmayı öğren: Kontrol Et ve Sorunlar

1. **Bilerek hata yap:** `main.uw` dosyasında 9. satırdaki `on game.start {` satırını geçici olarak `on game.start:` yap.
2. **Kontrol Et:** Üst çubuktaki daire-içi-tik simgesi ya da menü **Çalıştır → Kontrol Et (uw check)** ya da `Ctrl+K` → "Kontrol Et". Studio `uw check --json <klasör>` çalıştırır (`studio/src-tauri/src/commands.rs:1947-1971`), **Sorunlar** panelini açar ve durum çubuğunda `Sorunlar (1 hata)` belirir.
3. **Beklenen sonuç:** Sorunlar panelinde kırmızı `×` ile bir satır: dosya `main.uw`, konum `9:14`, mesaj `expected '{', found ':'`. Satıra tıkla → Editör o satırda açılır (`panels/problems/index.tsx:272-375`). Konsol: `Kontrol bitti: 1 sorun`. Panelin üstünde `Tümü 1` ve `Hata 1` çipleri olur.

> **[EKRAN GÖRÜNTÜSÜ YERİ 4:** Sorunlar paneli açık: üstte "Tümü 1" ve "Hata 1" çipleri; altında `main.uw` adı, sağda `9:14` konum rozeti, kırmızı `×` simgesi ve `expected '{', found ':'` mesajı. Sol araç çubuğunda Sorunlar simgesinde kırmızı `1` rozeti; durum çubuğunda `Sorunlar (1 hata)`; Konsol'da `Kontrol bitti: 1 sorun`.**]**

4. **Düzelt:** `:` yerine `{` yaz (kapanış `}` zaten yerinde), `Ctrl+S`, tekrar **Kontrol Et**. Beklenen: Sorunlar paneli "Kontrol temiz görünüyor" der; durum çubuğu `Sorun yok`; Konsol `Kontrol bitti: 0 sorun`.

**Başka gerçek hatalar (denemek için; bu belge yazılırken `uw check` ile alındı):**

- `let b = 1 + "x"` (sayı + metin) → `error[E0302]: '+' needs numbers, found number and text` ve `= help: write a number on each side of '+', e.g. gold + 100`.
- `class Camp { nights = 0 }` (`max` yok) → `error[E0301]: a 'class' needs its maximum size: class Camp max N { ... }` ve `= help: add 'max N' after the class name, e.g. class Camp max 16 { nights = 0 }`.
- Bir kayıtta olmayan alan: `new troop deneme like swadian_recruit { weapon 3 }` → `error: troop has no field 'weapon'` ve `= help: its fields are: id, name, plural_name, troop_flags, ...`.
- Kapanış süslü parantezini silmek → `error: this '{' is never closed: expected '}'`.
- `wait` doğrudan `on game.start` içinde → `error: 'wait' belongs in a function's own steps: put it in a fn (the function becomes a flow) and start that function here`.

- **İpucu:** Hata ve yardım satırları İngilizcedir; neyin yanlış olduğunu ve nasıl düzelteceğini söyler. Terminalde `uw why "<hata metni>"` komutu, yapıştırdığın hatayı ilgili kit tuzak notlarıyla açıklar (`crates/uw_cli/src/main.rs:113-115`). Hata varken derleme yapılmaz; `uw build` hata sayısını söyleyip `... found; nothing was built` der.

---

## 6. Kayıt düzenle: Tablo Editörü (birlik / eşya / parti)

- **Ne yapılacak:** Örnek modun kervan partisinin adını Tablo Editörü'nde değiştir; Studio'nun `.uw` kaynağına gerçekten yazdığını gör.
- **Nerede:** Sol dikey çubuktan **Tablo** simgesi ya da menü **Mod → Tablo Editörü** (komut paleti: "Tablo Editörü").
- **Panel ne gösterir?** Projenin `.uw` dosyalarındaki kayıt bildirimleri: `new ... like ...` (rozet `yeni`) ve `override ...` (rozet `override`). Native'in bütün kayıtları değil, dosyalarınızda yazılı olanlar listelenir (`table_records.rs:1-15`). Üst çubukta: tablo seçici ("Tablo ara (parties, troops, items…)"), kayıt süzgeci ("Kayıt ara (id)..."), kayıt sayacı, `Atlas bağlı` / `Atlas yok` göstergesi, **Yenile** ve **Kaydet** düğmeleri. Her alan `yazılan` (bu dosyada yazılmış) ya da `kalıtım` (`like` tabanından geliyor) diye işaretlenir.

**Adımlar:**

1. Tablo seçiciden `parties` tablosunu seç.
2. Soldaki listeden `guild_caravan` kaydına tıkla (rozeti `yeni`). Sağ başlıkta `party.guild_caravan` ve `like party.main_party` yazar; sağında `Tümü (N)` / `Yazılanlar (M)` çipleri ve `Kodu Aç` düğmesi vardır.
3. `name` alanını bul (`"Lonca Kervanı"`). Kutuya tırnaksız `Altın Kervan` yaz. Toolbar'da mavi **Kaydet (1)** düğmesi belirir.
4. **Kaydet (1)** düğmesine bas.

- **Beklenen sonuç:** Konsol'a `✔ Tablo kaydı kaydedildi: party.guild_caravan (features/caravan.uw)` düşer; Kaydet düğmesi pasifleşir. `Kodu Aç`'a basarsan Editör `features/caravan.uw` dosyasını o bildirimin satırında açar; 9. satır `name = "Altın Kervan"` olmuştur (diğer satırlara dokunulmaz) (`panels/tables/index.tsx:328-361, 594-611, 806-818`; `table_records.rs:1041-1072`).

> **[EKRAN GÖRÜNTÜSÜ YERİ 5:** Tablo Editörü. Üst çubuk: tablo seçici `parties`, "Kayıt ara (id)..." kutusu, "N kayıt · 1 değişiklik" sayacı, yeşil "Atlas bağlı", sağda "Yenile" ve mavi "Kaydet (1)". Soldaki listede `guild_caravan` + `yeni` rozeti + kaydedilmemiş noktası (●). Sağda başlık `party.guild_caravan` + `like party.main_party` + `Tümü` / `Yazılanlar` + `Kodu Aç`; altında `name` alanı `Altın Kervan` yazılı.**]**

> **[EKRAN GÖRÜNTÜSÜ YERİ 6:** Kaydettikten sonra `features/caravan.uw` Editör'de açık: 8-15. satırlardaki `new party guild_caravan like party.main_party { ... name = "Altın Kervan" ... }` bildirimi; Konsol'da `✔ Tablo kaydı kaydedildi: party.guild_caravan (features/caravan.uw)` satırı.**]**

**Veri kaybına karşı korumalar (bilmen iyi olur):**

- **Doğrulamadan yazmaz:** Kaydetme önce yeni metni yeniden ayrıştırır, kayıt katmanıyla doğrular; geçersiz değer yazılmaz. Hata olursa panelde kırmızı şerit `Kaydedilemedi: ...`, Konsol'da `✖ Tablo kaydı kaydedilemedi: ...` görünür.
- **Dış değişiklik:** Dosya panel açıkken dışarıdan değiştiyse kaydetme reddedilir: `dosya kaydetirken değişti (diskteki içerik okunanla aynı değil) — yazma iptal; yeniden deneyin`. **Yenile**'ye basıp düzenlemeyi tekrar yap.
- **Kapatma koruması:** Kaydedilmemiş taslak varken sekmeyi/pencereyi kapatırsanız `Kaydedilmemiş tablo düzenlemeleri var. Atılırlarsa bu değişiklikler silinecek. Yine de devam etmek istiyor musun?` diye sorulur. **Vazgeç** derseniz hiçbir şey kaybolmaz.
- **Atomik kayıt:** Diske yazma önce geçici bir dosyaya yapılır, sonra hedefin üzerine tek adımda taşınır; yarıda kesilse eski dosya bozulmadan kalır (`platform.rs:192-235`). Editörün `Ctrl+S` kaydı da aynı yolu kullanır.
- **Silme Geri Dönüşüm Kutusu'na:** Gezgin'de silmek kalıcı değildir; dosya/klasör Geri Dönüşüm Kutusu'na taşınır. Kutu reddederse hiçbir şey silinmez: `Geri Dönüşüm Kutusu'na taşınamadı, hiçbir şey silinmedi: ...` (`commands.rs:442-448`).

- **`Atlas yok` derse:** Kalıtım değerleri görünmez ve kaydetme güvenlik gereği reddedilir: `Atlas bulunamadı — doğrulama yapılmadan yazma yapılmaz (uw setup çalıştırın ya da UW_ATLAS ayarlayın).` Çözüm: terminalde `uw setup` çalıştırın; proje depo içindeyse `target\uw-staging\atlas.json` yeterlidir; başka yerdeyse `UW_ATLAS` ortam değişkenini bu dosyaya gösterin.
- **Karakter Stüdyosu (okuma + önizleme):** Sol çubukta **Karakter**. Projedeki asker kayıtlarını (`caravan_leader` gibi), seviye/özellik çiplerini ve `Ekipman (N)` listesini gösterir; eşyanın yanındaki `3B` düğmesi BRF mesh'ini önizler. Buradan düzenleme yapılmaz; **Tabloda Düzenle** düğmesi Tablo Editörü'nü açar (`panels/character/index.tsx:1-9, 496-500, 573, 627`).

---

## 7. Komut paleti ve kısayollar

- **Komut paleti:** `Ctrl+K`, `Ctrl+Shift+P` ya da `F1` (üst çubuktaki arama kutusu da açar). Üstteki sekmeler: **Komutlar · Dosyalar · Kayıtlar · Kısayollar**. "Komutlar"da yazın: ör. `derle`, `tablo`, `tema koyu`, `kontrol`. `Enter` çalıştırır, `Esc` kapatır (`keybindings.ts:144-320`; `CommandPalette.tsx:57-62, 639-654`).

> **[EKRAN GÖRÜNTÜSÜ YERİ 7:** Ortada komut paleti kutusu: üstte "Komutlar | Dosyalar | Kayıtlar | Kısayollar" sekmeleri ve sağda `Esc`; arama satırında "Komut, panel veya tema yazın…"; altında "Proje", "Çalıştır", "Paneller · ..." gibi grup başlıklarıyla komutlar ve sağlarında kısayol rozetleri (ör. `Derle (uw build)` yanında `Ctrl+Shift+B`).**]**

- **Dosya hızlı aç:** `Ctrl+P` (ya da paletin "Dosyalar" sekmesi). Yer tutucu: "Dosya adı veya yolu yazın… ( › komutlar, # kayıtlar)". `caravan` yazın → `features/caravan.uw`; `Enter` dosyayı Editör'de açar. Dosya modunda başa `>` yazarsan komutlara, `#` yazarsan kayıtlara geçer (`CommandPalette.tsx:608-615, 716-774`).
- **Kayıt arama:** `Ctrl+K` → "Kayıt Ara (Hızlı Aç)…" ya da dosya modunda `#`; tablo, kimlik veya alan adı yaz (`guild_caravan`); seçince kaynak satır Editör'de açılır (`CommandPalette.tsx:776-822`).

**Sık kullanılan varsayılan kısayollar** (bugünkü `keybindings.ts`; değiştirilebilir):

| İş | Kısayol | Ne yapar |
|---|---|---|
| Komut paleti | `Ctrl+K`, `Ctrl+Shift+P`, `F1` | Komut/araç ara |
| Dosya hızlı aç | `Ctrl+P` | Ada göre dosya aç |
| Derle | `Ctrl+Shift+B` | `uw build` + Konsol |
| Gezgin (kenar çubuğu) | `Ctrl+B` | Aç/kapat |
| Alt panel (Konsol/Sorunlar) | `` Ctrl+` `` | Aç/kapat |
| Projede ara | `Ctrl+Shift+F` | Referanslar paneli |
| Ayarlar ve tema | `Ctrl+,` | Ayarlar penceresi |
| Geri Al / Yinele | `Ctrl+Z` / `Ctrl+Shift+Z`, `Ctrl+Y` | Editör dışında ortak geçmiş; editörde Monaco'nun kendi geri alımı |
| Çıkış | `Alt+F4` | Pencereyi kapat (kaydedilmemişse sorar) |

- **Kısayolu değiştir:** `Ctrl+K` → "Kısayollar" sekmesi (ya da **Ayarlar → Klavye Kısayolları**). Komutu ara: **Değiştir** (yeni tuşa bas, `Esc` iptal), **+** (alternatif ekle), `×` (kaldır), **Sıfırla** (varsayılana dön), **Tümünü Sıfırla** (ikinci tıklama: `Emin misiniz? Tümünü Sıfırla`). Değişiklikler `keybindings.json` dosyasına (uygulama ayar klasöründe) JSON olarak yazılır, yerel depolamaya da aynalanır (`keybindings.ts:1-12, 578-591, 765-837`). Çakışmada `Bu kısayol zaten “…” komutunda kullanılıyor.`, geçersiz tuşta `Geçersiz kısayol: “…”. En az bir değiştirici tuş (Ctrl, Alt veya Shift) gerekli.` uyarısı çıkar.

---

## 8. Derle ve kur

- **Önce kaydet:** Editördeki değişiklikler `Ctrl+S` ile diske yazılmadıysa derlemeye girmez. Tablo Editörü kendi **Kaydet** düğmesiyle doğrudan diske yazar. Durum çubuğunda `● Değişti` görünüyorsa kaydedilmemiş iş var demektir.
- **Nerede:** Üst çubuktaki çekiç simgesi, `Ctrl+Shift+B`, menü **Çalıştır → Derle (uw build)** ya da komut paleti "Derle (uw build)".
- **Ne olur:** Studio proje klasöründe `uw build <proje klasörü>` çalıştırır; çıktı satır satır **Konsol** paneline akar (`store.tsx:1053-1060`; `commands.rs:2119-2175`). İki iş aynı anda koşmaz; biri çalışırken diğeri `Zaten bir iş çalışıyor; bitmesini bekleyin.` der.

**Beklenen Konsol çıktısı** (sayılar ve süre makineye göre değişir):

```text
▶ Derle: uw build C:\UW\ilk_mod
[1/4] Kontrol       N dosya · 'ilk_mod' (base native (default: no base in uw.toml))
[2/4] Kod üretimi   N dosya hazırlandı
[3/4] Kit derleme   Module System 1.171 çalışıyor (yaklaşık 20–30 sn)…
      ✓ N dosya X sn içinde derlendi
[4/4] Kurulum       C:\...\MountBlade Warband\Modules\ilk_mod
✓ Hazır — Warband başlatıcısında 'ilk_mod' modunu seçebilirsin.
✔ Derle bitti
```

- İlk derlemede kit henüz kurulu değilse üstte şu satırlar da görünür: `setup     downloading official TaleWorlds Module System 1.171 (1.3 MB)...`, `setup     Module System 1.171 ready at ...`, `setup     generating Native atlas from Module System 1.171...`, `setup     atlas ready at ...` (`setup.rs:267-412`).
- Başarısızlıkta `✖ Derle bitti (çıkış N)` ya da `✖ Derle başlatılamadı: ...` görünür; asıl hata mesajı üstteki satırlardadır.

> **[EKRAN GÖRÜNTÜSÜ YERİ 8:** Konsol paneli açık; üstte "Filtrele..." kutusu, sağda "Kopyala" ve "Temizle". Gövdede mavi `▶ Derle: uw build ...` satırı; ardından `[1/4]` ... `[4/4] Kurulum ...` satırları; yeşil `✓ Hazır — Warband başlatıcısında 'ilk_mod' modunu seçebilirsin.` ve `✔ Derle bitti`. Durum çubuğunda `Sorun yok`.**]**

- **Proje klasörüne ne yazılır?** Derleme, kayıt uyumluluğu için proje içindeki kilit dosyalarını güncelleyebilir: `slots.lock`, `flows.lock`, `variables.lock`, `quick_strings.lock`, değişen Native kaydı varsa `native.lock` (`build.rs:642-659`; `core_build.rs:2700-2726`). Bunlar derleme ürünüdür: **elle düzenlemeyin, silmeyin**; git kullanıyorsanız projeyle birlikte saklayın (eski kayıtların uyumu bunlara bağlıdır). Geçici derleme dosyaları proje dışında, UW'nin çalışma klasöründe tutulur (`target/uw-build/<ad>` ya da `%LOCALAPPDATA%\uw\build\<ad>`; `setup.rs:97-113`).
- **Kurulum güvenliği:** `uw build`, hedef `<Warband>\Modules\ilk_mod` yoksa `Modules\Native`'in kopyasını alır, üstüne üretilen dosyaları yazar ve `.uw-mod` işaretini bırakır. Klasör zaten varsa ve `.uw-mod` taşıyorsa yeni kopya yanda hazırlanır, eskisi kenara alınır, yenisi yerine konur; taşıma başarısız olursa eski kopya geri konur. `.uw-mod` yoksa dokunmaz (`build.rs:1270-1324`).
- **İpucu (`--no-install`):** Yalnız deneme derlemesi yapıp Warband klasörüne hiç dokunmamak için terminalde `uw build C:\UW\ilk_mod --no-install` kullanın; çıktı `[4/4] Çıktı         <...>\staging\out (--no-install)` olur ve `✓ Hazır — ...` satırı gelmez. Studio'nun **Derle** düğmesi her zaman kurulumlu derler.

---

## 9. Warband'da modu aç ve oyna

### 9.1 Studio'nun Oyna paneli

- **Aç:** Üst çubuktaki oynat simgesi ("Oyna ve rgl_log izle"), menü **Çalıştır → Oyna ve Günlük İzle** ya da komut paleti "Oyna".
- **Yap:**
  1. **Oyun exe** kutusuna Warband'ın `mb_warband.exe` yolunu yazın ya da klasör simgesiyle seçin (yer tutucu: `C:\Program Files (x86)\Steam\steamapps\common\MountBlade Warband\mb_warband.exe`).
  2. **Modül adı** açık projenin klasör adıyla kendiliğinden dolar (`ilk_mod`); **Ek argümanlar** da `-mod ilk_mod` olarak dolar. Modül adını değiştirmediğiniz sürece dokunmayın; değiştirirseniz "Özel modül adı (...), klasör adından (...) farklı." uyarısı çıkar.
  3. **Başlatmadan önce kontrol** listesine bakın: `Oyun dosyası: bulundu`, `Modules/ilk_mod: var`, `module.ini: var` (yeşil ✓) ve üstte son kontrol özeti, ör. `Kontrol: 0 hata, 0 uyarı (son kontrol)`. `Modules/ilk_mod` "yok" görünürse "Modül kurulu değil (UW projesi)" kutusu ve **Derleyip kur** düğmesi çıkar; ona basmak `uw build` ile derleyip kurar (`panels/play/index.tsx:898-1108`).
  4. **Oyunu başlat** düğmesine basın. Oyun ayrı pencerede açılır; Konsol'a `▶ Başlatıldı: ... (saat ...)` düşer.
  5. Sağ yarıda `rgl_log.txt` canlı akar (varsayılan: exe'nin yanındaki `rgl_log.txt`). Düğmeler: **Canlı izle**, **Yenile**, **Otomatik kaydır**, **Günlüğü kopyala**; hata satırlarını süzen anahtar ve `rgl_log.txt yolu` kutusu vardır. Oyun hiç açılmadıysa `log bulunamadı — oyun bir kez açılınca oluşur` yazar.

> **[EKRAN GÖRÜNTÜSÜ YERİ 9:** Oyna paneli iki sütun. Solda: "Oyun exe" kutusu + klasör simgesi; "Modül adı" (`ilk_mod`) ve "Ek argümanlar" (`-mod ilk_mod`); "Başlatmadan önce kontrol" başlığı altında yeşil ✓ ile "Kontrol: 0 hata, 0 uyarı (son kontrol)", "Oyun dosyası: bulundu", "Modules/ilk_mod: var", "module.ini: var"; altta mavi "Oyunu başlat" düğmesi. Sağda koyu zeminli `rgl_log.txt` akışı; üstte "Canlı izle", "Yenile", "Otomatik kaydır", "Günlüğü kopyala".**]**

- **İpucu:** `Oyunu başlat` düğmesi oyun exe yolu boşken pasiftir (ipucu: "Önce oyun exe yolunu girin veya seçin"). Log'da "Bir oyun dosyası açılamadı", "Seçilen modül bulunamadı ya da yüklenemedi" gibi tanı başlıkları çıkarsa önce `Modules\ilk_mod\module.ini` dosyasının yerinde olduğunu denetleyin.

### 9.2 Warband başlatıcısında modu seç (oyun içi adım)

1. Warband'ı normal yolla da başlatabilirsiniz (Steam ya da `mb_warband.exe`). Başlatıcı penceresinde **Modules** (Modüller) açılır listesini açın, **ilk_mod**'u seçin, oyunu başlatın (**Start Mount & Blade Warband**).
2. **Yeni Oyun** açın. **Beklenen:** oyun başlarken karşılama satırında sizin yazdığınız mesaj görünür (ör. `İlk modum çalıştı: Praven'de bir hesap defteri ve 140 dinar.`); Praven yakınında başlarsınız; para 140 dinar (ikinci alıştırmayı yaptıysanız 250). Modun çalıştığının en hızlı kanıtı budur.
3. **Bir şey ters giderse:** Oyna panelindeki `rgl_log.txt` akışına bakın ya da terminalde `uw log C:\UW\ilk_mod` çalıştırın; UW, log'daki betik hatalarını `.uw` dosya:satırına çevirir (`main.rs:137-139`).

> **[EKRAN GÖRÜNTÜSÜ YERİ 10:** Oyun içi: yeni oyun başladıktan sonra ekranda (bildirim/günlük satırında) değiştirilmiş karşılama mesajı; yakında Praven, envanterde temel eşyalar.**]**

- **Doğrulama notu:** Bu oyun içi adım bu belge yazılırken denenmedi; sahibinin oyunda bir kez denemesi gerekir. Şüphede eski kaydı değil **Yeni Oyun**'u kullanın; oyun kayıtlarının yedeğini tutun.
- **Aynı klasöre tekrar kurmak:** `Derle` dediğinizde `Modules\ilk_mod` güvenle yenilenir. Kurulum hata verirse oyunu kapatıp tekrar Derle'yi deneyin (açık oyun klasördeki dosyaları kilitleyebilir).

---

## 10. Sık hatalar ve çözümleri

| Gördüğünüz mesaj / belirti | Ne demek | Çözüm |
|---|---|---|
| ``could not find the `uw` binary. Set the UW_EXE environment variable ... cargo build -p uw_cli ...`` | Studio arka planda `uw` komutunu bulamıyor; kontrol, derleme çalışmaz. | `Ctrl+,` → **UW Ekosistemi & Güncelleme** → **PATH'e Kur / Eşitle (uw + uw studio)**; ya da `UW_EXE` ortam değişkenine `uw.exe` yolunu yazın. |
| Editör üstünde: ``UW dili sunucusu başlatılamadı: `uw` komutu PATH'te bulunamadı... tamamlama, hover, tanıma git ve yeniden adlandırma şu an kapalı.`` | Editörün canlı dil desteği (LSP) `uw` bulamadı. | Üstteki çözümü uygulayın; şeritteki "UW dili sunucusunu yeniden başlatmayı dene" düğmesine basın. |
| `Warband's Modules folder not found; pass --modules <folder> or --no-install` | Oyunun `Modules` klasörü otomatik bulunamadı (farklı disk/klasör). | Terminalde: `uw build C:\UW\ilk_mod --modules "D:\...\MountBlade Warband\Modules"`; ya da `UW_MODULES` ortam değişkenine Modules klasörünü yazıp Studio'yu yeniden başlatın (`setup.rs:416-420`). |
| `... already exists and was not made by uw; refusing to replace it (rename your mod or move that folder)` | `Modules\ilk_mod` zaten var ve UW'nin kurmadığı bir klasör. | Proje klasörünü başka adla kopyalayın (ör. `ilk_mod_2`) ya da o klasörü taşıyın; UW yalnız `.uw-mod` işaretli kurulumunun yerine yazar. |
| `a mod cannot be called Native` / `mod name '...' may only use letters, digits and _` | Mod adı `Native` olamaz; ad yalnız ASCII harf, rakam, `_` içerir. | Proje klasörünü ASCII harf/rakam/alt çizgiyle adlandırın. |
| `Atlas yok` ya da `Atlas bulunamadı — doğrulama yapılmadan yazma yapılmaz (uw setup çalıştırın ya da UW_ATLAS ayarlayın).` | Tablo Editörü kalıtım değerlerini okuyamıyor; güvenlik gereği kaydetmiyor. | `uw setup` çalıştırın; ya da `UW_ATLAS` ortam değişkenini `atlas.json` dosyasına gösterin. |
| `KAYIT KIRAR: ...; nothing was installed - rerun with --save-break-ok to accept the break (old saves may stop loading)` | Değişiklik eski kayıtları bozabilir; hiçbir şey kurulmadı. | Değişikliği geri alın (kilitli alanın ölçeğini/türünü değiştirmeyin). Bilinçli kabul ediyorsanız terminalde `uw build <klasör> --save-break-ok` — eski kayıtlar açılmayabilir. |
| `error: expected '{', found ':'` | Python alışkanlığıyla iki nokta yazılmış. | Bloklar süslü parantezle açılır: `on game.start { ... }`. |
| `error: this '{' is never closed: expected '}'` | Açılan blok kapatılmamış. | Eksik `}` ekleyin. |
| `error[E0302]: '+' needs numbers, found number and text` | Sayı ile metin toplanmaya çalışılmış. | İki tarafı da sayı yapın ya da metni `{sayi}` ile birleştirin; `= help:` satırı örnek verir. |
| `error[E0301]: a 'class' needs its maximum size: ...` | `class` tanımında `max N` yok. | `class Camp max 16 { nights = 0 }` biçiminde yazın. |
| `error: troop has no field 'weapon'` | Kayıt türünde olmayan alan adı. | Yardım satırındaki geçerli alanları kullanın (`troop` için `name`, `attributes`, `inventory`, `skills` ...). |
| `refusing to write inside the Module System kit folder: <yol>` | Kit klasörüne yazılmaya çalışılmış. | `Module_system 1.171` salt okunurdur; orayı proje olarak açmayın, düzenlemeyin. |
| Sorunlar'da "Kontrol yapılamadı" / Konsol'da `Kontrol başlatılamadı: ...` | `uw check` çalışamadı (genelde `uw` yok ya da çıktı güvenilir değil). | Mesajdaki ayrıntıya bakın; genelde `uw` yolunu düzeltmek (1. satır) yeterlidir. |
| Oyna panelinde `Modules/ilk_mod: yok` ve "Modül kurulu değil (UW projesi)" | Mod henüz kurulmamış. | **Derleyip kur** düğmesine basın ya da `Ctrl+Shift+B` ile Derle; kontrol listesini yenileyin. |
| `Başlangıç → Yeni Proje` formunda `Bu klasörde zaten uw.toml var: <yol>` | Seçilen klasörde zaten bir UW projesi var. | Başka bir ad/klasör seçin; mevcut projenin üstüne yeni iskelet yazılmaz. |
| `dosya kaydetirken değişti (diskteki içerik okunanla aynı değil) — yazma iptal; yeniden deneyin` | Panel açıkken dosya dışarıdan değişti. | Tablodaki **Yenile**'ye basın, düzenlemeyi tekrar yapıp **Kaydet**'e basın. |

---

## 11. Sonraki adımlar

- **Dili öğrenin:** `docs/ogretici/sal-e11-g1-00-giris.md` (menü, diyalog, `when`, `wait`) → `docs/ogretici/sal-e12-g2-index.md` (`class`, `override`, `std`, `assets`). Ayrıntılı başvuru: `docs/kilavuz/UW_KILAVUZU.md` ve `docs/guide.md`. Studio içinde **Akademi** paneli de adım adım dersler ve "Şimdi kontrol et" / "Tamamlandı işaretle" düğmeleri sunar (`panels/academy/index.tsx:33-158, 326`).
- **Studio atölyeleri:** **Harita Editörü** (`V` seç, `N` yeni yerleşim, `P` poligon, `C` daire, `R` rota, `Kaydet`), **Diyalog Grafı**, **Çeviri**, **3B Model**, **Varlıklar** / **Varlık Denetimi**, **Paketleme** ("Sürümü Yaz", "Zip Üret"), **Watch** (kayıt sonrası otomatik kontrol), **Simülasyon**, **Referanslar** (`Ctrl+Shift+F`), **Atlas** (dil sözlüğü).
- **Terminal komutları:** `uw check`, `uw build`, `uw why "<hata>"`, `uw log <klasör>`, `uw find "<metin>"`, `uw explain <ad>`, `uw words`, `uw view`, `uw graph`, `uw version`, `uw studio [klasör]`.
- **Proje hijyeni:** Her denemeyi ayrı bir kopyada yapın; kilit dosyalarını (`*.lock`) saklayın; git kullanın; oyun kayıtlarınızı yedekleyin. `examples/merchant` gibi örnekleri doğrudan düzenlemeyin.
- **Bilinen açıklar, elle denenecekler:** `docs/CHECKUP.md`. Buradaki oyun içi beklenti de (değiştirilmiş mesajın Yeni Oyun'da görünmesi, Tablo Editörü'nde değiştirilen kervan adının oyunda görünmesi) önce oyunda bir kez doğrulanmalıdır.

---

## 12. Dayanaklar ve doğrulama durumu

**Etiketlerin ve mesajların kod kaynağı** (2026-12-19 çalışma ağacı):

| Konu | Dosya:satır |
|---|---|
| Üst çubuk menüleri, komut kutusu, hızlı simgeler | `studio/src/components/TitleBar.tsx:354-442, 591-702` |
| Panel kaydı ve başlıklar | `studio/src/lib/panels.ts:116-436` |
| Sol araç çubuğu ve "Diğer araçlar" | `studio/src/components/ActivityBar.tsx:185-188, 319-385` |
| Durum çubuğu | `studio/src/components/StatusBar.tsx:67-74, 141-253` |
| Başlangıç ekranı / Yeni Proje | `studio/src/panels/welcome/index.tsx:14-22, 114-153, 216-301` |
| Komut paleti sekmeleri, mod geçişleri | `studio/src/components/CommandPalette.tsx:57-62, 608-615, 639-654, 680-822` |
| Komutlar, varsayılan kısayollar, keybindings.json | `studio/src/keybindings.ts:144-320, 516-526, 578-591` |
| Editör kaydetme, dış değişiklik şeridi | `studio/src/panels/editor/index.tsx:549-623, 1216-1303` |
| Sorunlar paneli | `studio/src/panels/problems/index.tsx:93-121, 194-235, 272-375` |
| Tablo Editörü (kaydet, Kodu Aç, korumalar) | `studio/src/panels/tables/index.tsx:285-361, 594-611, 806-818`; `studio/src-tauri/src/table_records.rs:953-1004, 1320-1403` |
| Karakter Stüdyosu | `studio/src/panels/character/index.tsx:1-9, 496-500, 573, 627` |
| Oyna paneli | `studio/src/panels/play/index.tsx:841-1108` |
| Derle / Kontrol akışı | `studio/src/store.tsx:887-913, 1014-1060`; `studio/src-tauri/src/commands.rs:1947-1971, 2119-2175` |
| `uw build` çıktısı, kurulum, kilit dosyaları | `crates/uw_cli/src/build.rs:570-640, 642-659, 1270-1324`; `crates/uw_cli/src/core_build.rs:497-501, 2587-2691, 2700-2726` |
| Atlas / kilit dosyası bulma, `uw` yolu, atomik yazma | `studio/src-tauri/src/table_records.rs:55-89`; `studio/src-tauri/src/platform.rs:30-119, 139-235` |
| `uw studio`, `uw setup`, otomatik kit | `crates/uw_cli/src/self_update.rs:358-382`; `crates/uw_cli/src/setup.rs:1-20, 97-113, 416-420` |

**Bu belge yazılırken koşulan kontroller ve sonuçları:**

- `./target/debug/uw.exe check examples/merchant` → `ok: no errors` (451 assumed-number notu gizlenmiş).
- Hata örnekleri (`uw check` ile geçici klasörlerde): `on game.start:` → `error: expected '{', found ':'`; `1 + "x"` → `error[E0302]: '+' needs numbers, found number and text` + yardım satırı; `class Camp { ... }` → `error[E0301]` + yardım; kayıtta `weapon` → `error: troop has no field 'weapon'` + alan listesi; kapanmamış `{` → `error: this '{' is never closed: expected '}'`; `display.message("Merhaba Türkçe")` → `ok: no errors`.
- Belge haritası testi (`crates/uw_cli/tests/docs_map.rs`, `every_document_is_on_the_map_and_every_map_entry_exists`): `1 passed; 0 failed` (aynı test kaynağı bu oturumda tek başına derlenip koşuldu; `cargo test --test docs_map -p uw_cli -q` başka bir ajanın kilitli tuttuğu `target/debug/uw.exe` yüzünden beklemede kaldı). `docs/ogretici/` zaten `docs/HARITA.md`'de bir klasör satırıyla kayıtlı olduğu için haritaya ayrı satır gerekmedi.

**Doğrulanamayanlar (dürüst işaret):**

- Studio penceresinin gerçek görünümü, ekran görüntüsü yerlerindeki öğelerin sırası/yerleşimi: bu belge yazılırken Studio açılıp gezilmedi (başka ajanlar `studio/src/` altında çalışıyordu). Etiketler koddan alındı; görsel doğrulama sahibinin ekranında yapılmalıdır.
- `uw build examples/merchant` (tam kit derlemesi) bu belge için koşulmadı; çıktı biçimi `build.rs`/`core_build.rs` kodundan yazıldı. Örnek projenin kit ile derlendiği `examples/merchant/README.md` ve `docs/CHECKUP.md` kayıtlarında vardır.
- Oyun içi adım (§9.2: başlatıcıda modu seçme, Yeni Oyun'da değiştirilmiş mesajı görme, değiştirilen kervan adının oyunda görünmesi) **oyunda denenmedi**; sahibinin oyunda denemesi gerekir.
