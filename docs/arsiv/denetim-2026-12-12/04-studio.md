# Denetim 04 — `studio/` (Tauri backend + React frontend) ve `editors/`

Kapsam: `studio/src-tauri/src` (commands.rs 3444 satır, lib.rs, state.rs, platform.rs, dto.rs), `studio/src` (store.tsx, App.tsx, api.ts, 14 panel, 5 bileşen), `studio/src-tauri/capabilities/default.json`, `tauri.conf.json` ve `editors/vscode/` (extension.js + 4 test betiği) satır satır tarandı. Kod değiştirilmedi; aşağıdaki her bulgu `dosya:satır` kanıtlıdır, kanıtlanamayanlar açıkça **şüphe** diye işaretlidir.

## Bulgular

### [KRİTİK] Ana kaydetme yolu atomik değil — kesinti anında dosya yarıda kesilir
- **Kanıt:** `studio/src-tauri/src/commands.rs:299-308` (`write_text_file` → `std::fs::write`, önce truncate); editörün Ctrl+S/kaydet yolu bunu kullanır (`studio/src/panels/editor/index.tsx:507`). Aynı dosyada atomik yazıcı zaten var ve yalnız Forge/Çeviri kullanıyor: temp-dosya + rename (`commands.rs:1476-1498`, `save_record_text_inner`).
- **Neden sorun:** Elektrik kesintisi/uygulama çökmesi yazma ortasında olursa `.uw` kaynak dosyası yarıda kesilmiş kalır — veri kaybı, projenin en ağır hata sınıfı. Atomik yol varken ana yolun zevzek `fs::write` olması savunulamaz. Aynı hastalık `write_image_file` zincirinde de var (`platform.rs:132-141` `write_bytes_with_parents` → `std::fs::write`).
- **Düzeltme:** `write_text_file` ve resim yazımını `write_text_atomically` deseninden (temp + rename) geçir.

### [KRİTİK] `run_check` bozuk/çöken `uw`'yu "temiz" diye raporlar
- **Kanıt:** `commands.rs:338-401` — stdout satır satır parse edilir, JSON olmayan satırlar sessizce atlanır (`:361-364`), summary/mesajsız nesneler atlanır (`:367-369`), **çıkış kodu ve stderr hiç kontrol edilmez**; sonuç boşsa `Ok(vec![])` döner. Frontend bunu doğrudan temiz sayar (`studio/src/store.tsx:858-867`, `setCheckState({status:"clean"})`).
- **Neden sorun:** Panik yapan, yanlış binary'ye denk gelen ya da çıktısını bozmuş bir `uw` → 0 tanı → "0 sorun, temiz" yanılgısı. Sessiz hata sınıfının derslik örneği.
- **Düzeltme:** Tanı bekleniyor ama çıkış kodu beklenmedik (ör. panic kodu) ve/veya stderr doluysa `Err` dön (stderr kuyruğunu mesaja ekle); atlanan bozuk satır sayısını yüzeye çıkar.

### [KRİTİK] StatusBar, kontrol hiç koşulmamışken "sorun yok" der
- **Kanıt:** `studio/src/components/StatusBar.tsx:20` store'dan `checkState`'i hiç almaz; `:73` koşulu yalnız `workspace && diagnostics.length===0`; `:113-118` bu durumda "sorun yok" basar. Oysa store kasten üç durum ayırır (`store.tsx:56-65`, klasör açılışında `:774-777` diagnostics boş + state `idle`).
- **Neden sorun:** Klasör açan kullanıcı anında "sorun yok" görür — kontrol koşulmamışken. Sorunlar paneli doğru davranırken alt çubuk yalan söyler; iki yüzey çelişir.
- **Düzeltme:** StatusBar `checkState` tüketsin: idle→"kontrol edilmedi", running→"kontrol ediliyor…", failed→hata göstergesi, yalnız clean→sorun yok.

### [KRİTİK] `window.confirm` bu kabukta çalışmıyor; 3 panel hâlâ onu kullanıyor, biri bunu inkâr eden yorumla
- **Kanıt:** Uygulamanın kendisi itiraf ediyor: `studio/src/App.tsx:218-220` ("window.confirm bu kabukta görünmeden false dönebiliyor") ve doğru desen `ask()` (`App.tsx:99-102, 234-238`). Buna rağmen `window.confirm` yaşıyor: `panels/editor/index.tsx:429` (kirliyken yeniden yükleme onayı — kullanıcı Tauri'de asla "evet" diyemez), `panels/team/index.tsx:689, 699, 711`, `panels/photo/index.tsx:955` (grep: ayrıca `:1497`). Fotoğraf paneli bir de yanlış gerekçe yazmış: `:947-948` "hazır onay penceresi deseni yok" — `ask` kullanımı ortada.
- **Neden sorun:** Üç panelin veri-koruma onayları sessizce hep `false` döner; koruma var sanılır, pratikte akış kilitlenir. Kök neden mimari: `ExitGuard` senkron `boolean` (`store.tsx:48-54`), asenkron `ask()`'a sığmıyor, herkes `window.confirm`'e kaçmış.
- **Düzeltme:** Koruyucu tipini asenkron yap (`Promise<boolean>`), tüm onayları dialog eklentisinin `ask()`'ına taşı.

### [ORTA] BRF vertex renkleri ve tanjantları sözleşme uyumsuzluğundan sessizce düşüyor
- **Kanıt:** Backend renkleri **u32/vertex** gönderir (`commands.rs:2556, 2596-2599`), tanjantları **f32 üçlü** gönderir (`:2572-2575, 2601`; `dto.rs:163-167` de "triples" der). Frontend renkleri `decodeF32` ile okuyup vertex başına 3/4 bileşen bekler (`panels/model3d/index.tsx:162-168`) — u32'nin f32 yorumu uzunluğu vertex sayısına indirir → `colorItemSize` hep 0 → renkler atılır; tanjantta da `vertexCount*4` şartı (`:172-175`) üçlü veriyle asla tutmaz.
- **Neden sorun:** Özellik (vertex color / tangent) kodda var, ekranda yok; hata değil sessizlik — kimse fark etmez.
- **Düzeltme:** Renkleri `decodeU32` ile okuyup RGBA bileşenlerine açmak ya da backend'i RGBA f32'ye çevirmek; tanjant kabulünü üçlüye düzeltmek. İki taraf için ortak bir buffer-şekli testi.

### [ORTA] Ağır işlerin çoğu senkron komut — ana thread dakikalarca donabilir
- **Kanıt:** Async (`spawn_blocking`) komut yalnız 5 tane: `commands.rs:404, 411, 924, 951, 982`. Kalan her şey senkron: 256 MB'a kadar BRF parse (`:2275, :2451`, sınır `:1819-1837`), 25 MB görsel decode+PNG encode (`:530`), `load_mod` (`:27`), `project_records` (`:1279`) ve **`photocraft_ensure` (`:1775`) — içinde `--max-time 900` saniyelik curl indirmesi (`:1738-1743`)**. Tauri v2'de senkron komut ana thread'de koşar; desenin kendisi (bazı komutların bilinçli `spawn_blocking`'li olması) farkında olunduğunu gösteriyor.
- **Neden sorun:** Büyük BRF açmak ya da ilk Photocraft indirmesi pencereyi 15 dakikaya kadar kilitler; donma = çökmüş sanıp zorla kapatma = kaydedilmemiş iş kaybı riski.
- **Düzeltme:** BRF parse, görsel çevirim, `photocraft_ensure`, `load_mod`'u da `async + spawn_blocking` desenine al.

### [ORTA] Geniş yürütme/yazma yüzeyi: keyfi program, keyfi exe, keyfi dosya yolu
- **Kanıt:** `run_capture_prog` program parametresini hiç denetlemez (`commands.rs:951-976`); frontend yalnız `git` çağırıyor (`panels/team/index.tsx:392, 530-531`) ama komut herhangi bir exe'yi çalıştırabilir. `launch_exe` keyfi yol spawn eder (`commands.rs:872-884`). Yazma komutları çalışma alanı köküyle sınırlı değildir, mutlak her yolu kabul eder (`write_text_file commands.rs:299-308`). İş tekilliği yalnız frontend'de (`store.tsx:739-742` `jobRef`); backend `run_job`'u arka arkaya koşabilir. Kit koruması salt metinsel (`platform.rs:111-123`, kanonikleştirme yok).
- **Neden sorun:** Tehdit modeli "webview kodu güvenilirdir" varsayımına dayanıyor; tek bir XSS/sessiz enjeksiyon, keyfi komut + keyfi dosya üzerine yazma demek. Üstüne `tauri.conf.json:12-23`'te CSP tanımsız (güçlendirme katmanı yok) ve izinler geniş/çakışık (`capabilities/default.json:7-22`: `core:default` + tek tek window izinleri, `dialog:default` + `allow-ask`, `opener:default`).
- **Düzeltme:** CSP ekle; `run_capture_prog`'u program tabanı (`git`) + alt-komut listesiyle kilitle; kullanılmayan komutları kaldır (aşağıda); izinleri en az yetkiye indir. **Şüphe:** Kit korumasının symlink/junction ile aşılıp aşılamayacağını denemedim — metinsel kontrol kanonikleştirmediği için aşılabilir görünüyor, doğrulanması gerekir.

### [ORTA] Photocraft "indir–aç–çalıştır" zincirinde bütünlük denetimi yok
- **Kanıt:** `commands.rs:1697-1731` GitHub API'den son sürüm URL'i alır; `:1738-1743` curl ile zip indirir (sağlamasını doğrulayan hiçbir sha256/imza yok); `:1750-1756` PowerShell'e string-interpolasyonlu `Expand-Archive -ExecutionPolicy Bypass` komutu verir; panel indirilen exe'yi doğrudan çalıştırır (`panels/photo/index.tsx:1537-1542`).
- **Neden sorun:** Upstream release hesabı ele geçirilirse ya da asset değiştirilirse Studio, doğrulanmamış kodu kendi yetkisiyle çalıştırır. Teklif olarak işaretliyorum: yol bilgisindeki tek tırnak komutu bozma ihtimali **şüphe** (kullanıcı adı kaynaklı yol nadiren `'` içerir, kanıtlamadım); zip-slip davranışı da PowerShell'in kendisine emanet — o da **şüphe**.
- **Düzeltme:** Sürümü + sha256'yı sabitle, indirmede karşılaştır; PowerShell betiğini string yerine parametreyle besle.

### [ORTA] Fotoğraf paneli "gizli" ama ölü değil: 3280 satır + canlı indirme komutları
- **Kanıt:** `store.tsx:40-42` `PHOTO_PANEL_HIDDEN = true`; girişler kapanmış (ActivityBar:219, CommandPalette:132, TitleBar:390). Ama panel lazy-import ve dock bileşeni olarak kayıtlı (`App.tsx:30, 67`), standalone dalı duruyor (`:76, 426-434`), ve panelin çağırdığı `photocraft_path`/`photocraft_ensure` komutlarının **başka çağıranı yok** (grep: yalnız `photo/index.tsx:586, 1537`).
- **Neden sorun:** Gizli özellik, bakımsız ama çalışır durumda bir indirme+yürütme yüzeyi bırakıyor. **Şüphe:** Kaydedilmiş dock düzeni (`App.tsx:284-291` `fromJSON`) eski "photo" panelini diriltebilir; `openPanel` koruyucusu (`store.tsx:678-686`) geri yükleme yolundan geçmez — zincir kanıtlı, pratikte denemedim.
- **Düzeltme:** Ya panel + Photocraft komutları gerçekten silinsin (ölü kod + yüzey), ya bayrak chunk-dışlamayla uygulanıp geri yüklenen düzende photo bileşeni filtrelensin.

### [ORTA] `project_records` ve `save_record_text` sessizce eksik veri sunar
- **Kanıt:** Kapasiteler tanımlı ama hiç yüzeye çıkmıyor: 200 dosya / 4 derinlik / 8 MB (`commands.rs:1031-1036`); okunamayan, UTF-8 olmayan ya da bütçeyi aşan dosyalar `continue` ile yutulur (`:1286-1298`). `save_record_text_inner` da okunamayan dosyayı atlar (`:1537-1539`) ve sonra "alan bulunamadı" der (`:1545-1547`). Aynı sessizlik `list_files` tavanında da var: DTO'da truncated bayrağı yok (`dto.rs:53-60`), 4000 kayıt / 6 derinlik sınırı (`commands.rs:220-223`) frontend'e bildirilmez.
- **Neden sorun:** Forge/Çeviri, eksik tabloları "projenin tamamı" diye gösterir; kayıt kayboldu sanılır, aslında tarama yarım kalmıştır.
- **Düzeltme:** Sonuç DTO'suna `warnings/truncated/skippedFiles` ekle; panel başlığında göster.

### [ORTA] Explorer yüklemesinde sıra koruması yok — eski klasörün listesi yeni klasörü ezebilir
- **Kanıt:** `panels/explorer/index.tsx:249-272` `load()` token/cancel olmadan `setEntries` yapar; `:274-282` workspace değişiminde yeniden koşar. Aynı hazard'ın çözümü store'da mevcut (`store.tsx:313-317` `folderSeqRef`) ve Play panelinde de uygulanmış (`panels/play/index.tsx:533-536`).
- **Neden sorun:** Yavaş diskte A klasörünün geç gelen listesi B'nin ağacının üzerine yazılır; kullanıcı yanlış klasörü düzenlediğini sanabilir.
- **Düzeltme:** `load`'a seq token + cleanup (store/Play deseni).

### [ORTA] Frontend test altyapısı sıfır; 926 satırlık store ve tüm paneller korumasız
- **Kanıt:** `studio/package.json:6-11` test betiği yok, bağımlılıklarda test koşucusu yok (`:27-36`). Store'un saf ve test-edilebilir diye işaretlenmiş işlevleri (`store.tsx:72-113` fingerprint/sınıflandırma/değişim hesabı, `:124-165` recent-folders) için yorumun kendisi itiraf ediyor: `:75-76` "şu an vitest yoktur". Rust tarafında 53 `#[test]` saydım (state 9, platform 10, lib 14, commands 20) — asimetri utanç verici.
- **Düzeltme:** Vitest ekle; önce `store.tsx` saf işlevleri + `runCheck` durum makinesini kilitle.

### [ORTA] `read_text_file` sınırı okuduktan sonra kontrol ediyor — 32 MB sınırı bellek koruması değil
- **Kanıt:** `commands.rs:289-296`: metadata → `fs::read` (tüm dosya belleğe) → tekrar kontrol. Sınır `platform.rs:124-131, 143` (32 MB). Aynı desen BRF okumasında da var (`commands.rs:1828`). `read_log_tail`'da satır parametresinin üst sınırı hiç yok (`:890-912`, `want` sınırsız `VecDeque`).
- **Neden sorun:** Gigabayt boyutunda dosya "okunamadı" hatası vermeden önce belleğe sığmaya çalışır; sınır kâğıt üstünde.
- **Düzeltme:** `take(MAX+1)` ile sınırlı okuma; log satırında makul tavan (ör. 100k).

### [ORTA] VS Code uzantısı: sınırsız çıktı toplama, stderr çöpe, süre aşımı yok → yanlış "temiz"
- **Kanıt:** `editors/vscode/extension.js:294-353` — dört koşucu da `stdout += chunk` ile sınırsız biriktirir, `stderr.on('data', () => {})` ile hataları yutar, çıkış koduna bakmadan `resolve(stdout)` der. Çağıran taraf çıktıyı boş bulunca koleksiyonu temizler (`:497-498`).
- **Neden sorun:** `uw` takılırsa editör sonsuza dek bekler; bozulmuş/eksik bir `uw` çıktısı boş listeyle "sorun yok"a dönüşür (Studio'daki KRİTİK bulgunun aynısı, ikinci cephede).
- **Düzeltme:** Çıktı tavanı + timeout/kill + kod/stderr'i tanıya çevirme.

### [ORTA] VS Code uzantısı: başarısız önbellek oturum boyu yapışır, `check()` yarışında sıra koruması yok
- **Kanıt:** Çekirdek sözlük: `.catch(() => boş)` sonucu `loaded`'a kalıcı yazılır (`extension.js:359-369`), geçersiz kılma yolu yok. Legacy yollar da öyle: `wordsFor` catch→`[]` (`:515-522`), `explainFor` catch→`undefined` (`:527-535`); temizlik yalnız names/lib/fns kaydedilince (`:571-580`). `check`'te (`:461-499`) token yok: art arda iki kayıt, sırası ters biten `uw check` ile eski tanıları yeni sanır.
- **Neden sorun:** İlk hover'da `uw` PATH'te değilse tamamlama/hover o oturumda ölüdür — kullanıcı `uw`'yu kurup düzeltemez, pencereyi yeniden açması gerekir, sebebi de hiçbir yerde yazmaz.
- **Düzeltme:** Hataları önbellekleme (ya da TTL); `check`'e seq token.

### [KÜÇÜK] Dört ayrı yerde kopyalanmış "savunmacı" create yardımcısı — artık gereksiz ve ölü dal içeriyor
- **Kanıt:** `validateCreateName` + `createDirApi` bire bir iki kez: `components/TitleBar.tsx:35-54` ve `panels/explorer/index.tsx:55-74`. İkisi de "başka şeritte bağlanacak, o gelene dek savunmacı" diyor (`TitleBar:46-47`) ama `api.createDir` zaten tipli ve var (`api.ts:258-260`, backend `commands.rs:323-326`).
- **Düzeltme:** Yardımcıları sil, iki taraf da `api.createDir` çağırsın; doğrulamayı tek kaynağa (api/store) taşı.

### [KÜÇÜK] Kullanılmayan ama kayıtlı komutlar: `locate_uw`, `run_capture`
- **Kanıt:** `api.ts:271` (`locateUw`) ve `:303` (`runCapture`) için `studio/src` içinde çağrı yok (grep yalnız tanımlar + bir yorum `:366`); backend kayıtlı duruyor (`lib.rs:50, 57` civarı handler listesi).
- **Neden sorun:** Ölü yüzey; komut sayısı hesabı da (29) ölü ağırlık içeriyor.
- **Düzeltme:** Handler + api sarmalayıcıyı kaldır (29→27, DEVIR notunu güncelle) ya da çağıranını yaz.

### [KÜÇÜK] Sessiz yutulan hatalar envanteri
- **Kanıt:** `App.tsx:158` (`initialFolder` catch→`undefined`: CLI klasörü sessizce kaybolur), `App.tsx:267` (pencere kapatma koruyucu dinleyicisi kurulamazsa sessiz — koruma düşer), `store.tsx:553` (`onLog` koparsa sessiz), `panels/decompile/index.tsx:647-649` (kopyala başarısızsa ne onay ne hata), `panels/photo/index.tsx:709-711` (kalıcı okuma hatası sonsuz sessiz tur), `panels/flow/index.tsx:1427, 1465, 1512` (`void rf.fitView()` promise'i senkron try/catch **yakalayamaz** — rejeksiyon yalnız App'in `unhandledrejection`'ına düşer, `App.tsx:167-169`). Ölçek olarak: yalnız-yorumlu boş catch'lar dosyaya yayılmış — fotoğraf panelinde 26 adet (`photo/index.tsx:638, 709, 782, 835, 886, 1133, 1225, 1247, 1280, 1311, 1327, 1375, 1399, 1757, 1832, 1844, 1864, 1880, 1898, 1931, 1952, 1979, 1993, 2011, 2025, 2038`), ayrıca `forge/index.tsx:834` ve App dock kurulumundaki best-effort'lar (`App.tsx:134, 300, 351, 364, 370`). Hepsi tek tek bug değil; desen bu: hata yutmak varsayılan, yüzeye çıkarmak istisna.
- **Düzeltme:** En azından App/store noktalarında `pushConsole` ile görünür kıl; flow çağrılarına `.catch(() => {})` ekle ya da `void`'u kaldırıp hatayı panel durumuna bağla.

### [KÜÇÜK] Boş proje oluşturma: her okuma hatası "klasör boş" sayılır, yarım proje geri alınmaz
- **Kanıt:** `panels/welcome/index.tsx:158-163` — `readTextFile(uw.toml)` catch'i (yetki hatası dahil) `occupied=false` yapar; ardından `createDir` + iki `writeTextFile` (`:168-170`) zincirinde ikinci yazım patlarsa yazılmış ilk dosya ortada kalır.
- **Düzeltme:** Yalnız "dosya yok" (os error 2) boş sayılsın; oluşturma başarısızsa yazılanları temizle.

### [KÜÇÜK] `studio/tsconfig.json:16-17` kullanılmayanları kapatıyor — ölü importlar derlemeden kaçar
- **Kanıt:** `noUnusedLocals/noUnusedParameters: false`. Sonuç: editör toolbar'ında karşılığı olmayan ikon importları (`panels/editor/index.tsx:11` içindeki `Save, Play, Plus, Minus, Check` — render'da yalnız `WrapText` var, `:959-988`) ve benzerleri yeşil kalır.
- **Düzeltme:** İki bayrağı `true` yap, ölüleri süpür.

### [KÜÇÜK] Şiddet normalizasyonu üç farklı yerde üç farklı kural
- **Kanıt:** Sorunlar paneli alias kabul eder (`panels/problems/index.tsx:44-49`), StatusBar yalnız birebir `"error"` arar (`StatusBar.tsx:25-28`), ActivityBar aynısı (`components/ActivityBar.tsx:173-174`), editör işaretleri error/non-error ikiliğine indirger (`panels/editor/index.tsx:837`).
- **Neden sorun:** Backend yalnız error/warning üretiyorsa fark gizli kalır (`problems/index.tsx:42` yorumu) — ama "sayılar çelişemez" iddiası yalnız tek panelde doğru.
- **Düzeltme:** Tek normalizasyon yardımcısını api/store'a koy, üçü de onu kullansın.

### [KÜÇÜK] İki anahtar kelime listesi, senkron testi yok — drift garanti
- **Kanıt:** Studio Monarch listesi `monacoSetup.ts:11-56` (try/catch/switch/match/struct var); VS Code çekirdek listesi `editors/vscode/extension.js:143-148` (per/list/migrate/to var, öbürleri yok). Yorumlar farklı niyetler saysa da iki kaynak gerçeği bakımsız bırakılmış.
- **Düzeltme:** Tek JSON'dan üret ya da eşitlik testi ekle. (Kısmen **şüphe**: listeler kasıtlı farklı kapsamda olabilir, kanıtlanmış drift değil, kanıtlanmış senkronsuzluk.)

### [KÜÇÜK] Ölü `windows` bağımlılığı + bayat gömme yorumu + çakışan sabit
- **Kanıt:** `studio/src-tauri/Cargo.toml:26-29` `windows` crate'i gömme özellikleri (WindowsAndMessaging/Threading) ile duruyor; `src-tauri/src` içinde `windows::` kullanımı yok (grep: yalnız `std::os::windows` ve `commands.rs:1675`'teki, gömmenin hâlâ varmış gibi anlatan bayat yorum). Panel gömmenin kaldırıldığını söylüyor (`panels/photo/index.tsx:1588-1590`). Ayrıca `CREATE_NO_WINDOW` iki yerde tanımlı: `platform.rs:8` ve `commands.rs:19-20` (aynı modül ithal ederken).
- **Düzeltme:** Bağımlılığı ve yinelenen sabiti kaldır, yorumu düzelt.

### [KÜÇÜK] Döküman–kod çelişkileri küçük küçük birikmiş
- `api.ts:1-3` "frontend sınırın öbür yanına başka yoldan geçmez" der; `TitleBar.tsx:13` ve `App.tsx:11-12` doğrudan Tauri window/dialog API'sine gider. Sınır tanımı bulanık.
- VS Code ağacında iki `.vsix` artıgı yan yana durur (`uw-lang-0.2.0.vsix`, `uw-lang-0.3.0.vsix`); `package.json:5` sürüm 0.3.0 der — eski paket ölü ağırlık.
- Tema seçimi kalıcı değil (`store.tsx:309, 322-324` yalnız dataset yazar); editör görünümü/recent/dock kalıcı iken tema yeniden başlatmada sıfırlanır — tutarsızlık, hata değil.

### [NOT] **Şüphe:** Forge/Çeviri kayıt sırasında taslak kaybı yarışı
- **Kanıt (kod yolu kesin, zamanlama şüphe):** `panels/translate/index.tsx:736-761` ve `panels/forge/index.tsx:877-905` — kayıt başarılı olunca taslak temizliği, seçim değişmişse bile kayıt kimliği kontrolsüz yapılır (anahtar yalnız alan indeksi / `field:token`). Uçuş sırasında aynı alana yeni taslak yazılırsa silinebilir. Yerel invoke hızlı, pencere küçük.
- **Düzeltme:** Temizlikten önce seçili kaydın hâlâ aynı olduğunu doğrula (team panelindeki token deseni, `team/index.tsx:572-576` zaten doğru yapıyor).

### [NOT] **Şüphe:** UV çift çevirme varsayımı görsel doğrulamasız
- **Kanıt:** Backend v'yi çevirmeden gönderir ve kararın beklediğini söyler (`dto.rs:182-184`); frontend `(1-v)` + `tex.flipY=true` çifti kurar (`panels/model3d/index.tsx:148-160`). Çiftin tek dönüşüm yaptığı yorumu kanıt değil, varsayım; yanlışsa doku dikey ters görünür.
- **Düzeltme:** Phase-0 ekran görüntüsüyle kilitleyip yorumu kanıta çevirmek.

### [NOT] **Şüphe:** Bilinmeyen kayıt türünde naif çoğul → hayalet tablo
- **Kanıt:** `kind_to_table` bilinmeyeni naif çoğulla eşler (`commands.rs:1060-1088`), davranış testle kilitli (`lib.rs:240-243`). Gerçek tablo adı `towns` değilse Forge/Çeviri hayalet tablo gösterir. Doğru isimleri bilmeden kesin hüküm veremem.

## Temiz çıkan alanlar

- **29 komut iddiası doğru:** `lib.rs:36-66` handler listesi 29 kayıt, `commands.rs`'te 29 `#[tauri::command]`, `api.ts:226-354` 29 `invoke("…")` — üç küme bire bir örtüşüyor (DEVIR'deki not doğrulanmış sayılır).
- `save_record_text` zinciri örnek nitelikte: belirsizlikte reddetme + atomik yazım + tur testleri (`commands.rs:1500-1563`, testler `:2670+`).
- Kit klasörü yazma koruması ve boyut sınırları mevcut ve testli (`platform.rs:111-143`, `lib.rs:284-301`) — sınırları yukarıda not edildi ama mekanizma var.
- BRF önbellekleri sınırlı ve gerekçeli dokümante (`state.rs:142-228`); stat-only anahtar takası açıkça yazılmış.
- `store.tsx` yarış korumaları (folder/check seq, `store.tsx:313-317, 851-862`) bilinçli ve yerinde; Sorunlar panelinin checkState disiplini (`store.tsx:56-65`) doğru tasarlanmış — sorun onu tüketmeyen StatusBar'da.
- XSS için klasik kapılar kapalı: `studio/src` içinde `dangerouslySetInnerHTML`/`innerHTML`/`eval` yok (grep: eşleşme yok); VS Code koşucuları shell'siz argv ile spawn ediyor.
- Panel çökmesi pencereyi götürmüyor: ErrorBoundary + `unhandledrejection` konsol beslemesi (`App.tsx:162-176`, `components/ErrorBoundary.tsx`).
- Dinleyici sızıntısı yok: tüm dosyalarda `addEventListener`/`removeEventListener` sayıları dengeli (App 3/3, editor 3/3, CommandPalette 1/1, TitleBar 2/2, explorer 1/1, photo 3/3, store 2/2). Frontend'de doğrudan `fetch`/http çağrısı da yok — her şey Tauri köprüsünden geçiyor.
- Rust tarafı test disiplini güçlü (53 `#[test]`); VS Code tarafında parse/hover/words test betikleri gerçek sözleşmeyi kilitliyor (`editors/vscode/test/parse.test.js:27-73`).
