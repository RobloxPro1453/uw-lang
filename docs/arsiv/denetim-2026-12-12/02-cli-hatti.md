# Denetim 02 — CLI Hattı (`uw_cli`, `uw_check`, `uw_decomp`, `uw_emit`, `uw_record_patch`)

Kapsam: `uw build` / `uw check` / `uw decompile` / `uw coverage` ve records katmanı; özellikle kayıt/silme/taşıma akışları, kilit dosyaları (`slots.lock`, `flows.lock`, `variables.lock`, `quick_strings.lock`, `native.lock`, `assets.lock`, `uw.lock`), panikler, sessiz hatalar, ölü kod ve dokümantasyon-kod çelişkileri. İnceleme yalnız okuma + grep + iki canlı doğrulama koşusuyla yapıldı (boş klasöre `uw decompile`, `reserved 007` içeren modda `uw check`); kod değiştirilmedi. Test sayıları ölçülmüştür: `uw_cli/tests` 176, `uw_cli/src` içi 390, `uw_check/src` 49, `uw_decomp/tests` 117, `uw_decomp/src` 182, `uw_emit/src` 22, `uw_record_patch` toplam 4 test (`#[test]` sayımı).

---

## Bulgular

### [KRİTİK] SAL-E04 "kayıt kırar" kapısı, kilitler çoktan yazıldıktan sonra çalışıyor; ret, değişikliği geri almıyor

- **Kanıt:** Snapshot `crates/uw_cli/src/build.rs:410` (`sal_e04_snapshot(&dir)`), sonra `save_kept_order` `build.rs:541`'de `variables.lock`/`quick_strings.lock`'u proje klasörüne yazar (`build.rs:585-590`), kapı ancak `build.rs:545`'te (`sal_e04_report_and_gate`) çalışır. Core yolda daha kötüsü var: `slots.lock`/`flows.lock` kapıdan çok önce, `crates/uw_cli/src/core_build.rs:1971` ve `core_build.rs:2015`'te yazılır; snapshot kuyrukta (`build_checked_with`, `build.rs:410`) alındığı için iki çekirdek kilit karşılaştırmaya bile girmez. Kod bunu kendisi itiraf ediyor: `build.rs:610-616` ("their classification is dormant until the integrator snapshots...").
- **Neden sorun:** Kapı reddederse mesaj `build.rs:830` "nothing was installed" der — doğru ama eksik: kilitler çoktan değişmiştir. Sonraki build yeni kilidi baz alır, kapı sessizce geçer; yani kırıcı değişiklik tek seferlik reddin ardından ikinci çalışmada görünmez olur. Kaydedilmiş oyunları koruduğu iddia edilen mekanizma, tam da koruması gereken dosyaları önce kendisi yazıyor.
- **Öneri:** Snapshot'ı `core_build::run` girişine al; `slots.lock`/`flows.lock`/`variables.lock` yazımlarını kapı sonrasına ertele ya da ret durumunda eski metinleri geri yükle. "Nothing was installed" mesajına "kilitler değişti" uyarısı ekle.

### [KRİTİK] `install()` eski çalışan modu silip yerine yerinde kopyalıyor; kopya yarıda kalırsa elde yarım mod kalır

- **Kanıt:** `crates/uw_cli/src/build.rs:1103-1116`: `dest.exists()` + marker varsa `fs::remove_dir_all(&dest)` (1103-1110), ardından `copy_tree(&native, &dest)` (1112), **ortada** marker yazımı (1113), sonra `copy_tree(out, &dest)` (1114). Koruma yalnız marker varlığına bakar (1104-1109).
- **Neden sorun:** Native kopyası ya da overlay kopyası disk dolu / kilitli dosya / izin hatasıyla yarıda kesilirse önceki çalışan kurulum gitmiş, yerine yarım kopya kalmıştır. Marker overlay'den önce yazıldığı için yarım klasör "uw-mal" sayılır, sonraki build onu da siler. Aynı desen `install_languages`'ta da var (aşağıda ORTA).
- **Öneri:** Kardeş geçici klasöre (`<name>.uw-tmp-<pid>`) kur, başarıda eskiyle atomik takas et. Projede doğru desen zaten var: `rename_module`'ın `write_new_file` + rollback'i (`core_build.rs:991-1000`, `1168-1192`) ve `assets.lock`'un beside+rename'i (`crates/uw_cli/src/assets.rs:1076-1092`). Bu desenleri `install()`'a taşı.

### [KRİTİK] Kilit dosyaları atomik yazılmıyor ve build'in kilit dosyası (lock-file) üzerinde eşzamanlılık kilidi yok

- **Kanıt:** `flows.lock` doğrudan `fs::write` ile: `core_build.rs:1752`. `slots.lock` aynı şekilde: `core_build.rs:2015`. `variables.lock`/`quick_strings.lock`, `build.rs:590` üzerinden `uw_kitrun::write_latin1`'e gider; o fonksiyon da `fs::write`'dır (`crates/uw_kitrun/src/lib.rs:341-343`). Buna karşın aynı dosyada `rename_module`, "write whole beside the old one, sync, rename, rollback" düzenini uygular (`core_build.rs:991-999`, `1168-1192`) ve `assets.rs:1076-1092` beside+rename yapar. `ProjectLock` yalnız rename akışlarında kullanılır (`crates/uw_cli/src/rename.rs:205`, `core_build.rs:1113`); `core_build::run`'da hiç yoktur.
- **Neden sorun:** Elektrik kesintisi / süreç ölümü yazma anında kilidi yarıda bırakır: `fs::write` önce truncate eder. Sonraki build ya parse hatasıyla durur ya da "kilit yok" yoluna düşer (aşağıdaki sessiz-okuma bulguları). İki eşzamanlı `uw build` aynı projede kilitleri sırayla ezebilir; ikisi de "önceki kilidi okudum" sanır.
- **Öneri:** Üç kilit yazımını da `sal_d01_store_lock` desenine çek (beside dosyaya yaz + `sync_all` + rename). `core_build::run` ve `build_checked_with` girişine `ProjectLock::hold` ekle.

### [KRİTİK] `uw decompile`: retire, girdiler doğrulanmadan önce çalışıyor; manifest en sonda yazılıyor — yarıda kalan koşu eski çıktıyı silip hayalet dosyalar bırakıyor

- **Kanıt:** Yorum `crates/uw_cli/src/decompile.rs:562-565` "çıktı klasörü … her girdi doğrulandıktan sonra oluşturulur/silinir" diyor; kod tersini yapıyor: `create_dir_all(&out)` 583'te, `retire_previous(&out, ...)` 588'de, oysa `.txt` okumaları 590'dan sonra başlıyor. Retire manifestteki dosyaları siler (`decompile.rs:408-432`). Yeni manifest ise ancak en sonda, `decompile.rs:1196`'da yazılıyor.
- **Neden sorun:** Ayrıştırıcılardan biri panic ederse ya da süreç ölürse: eski çıktı zaten silinmiştir; bu koşunun yazdığı dosyalar manifestte yoktur, bir sonraki koşu onları retire edemez ve build keşfi (kökteki her `.uw`) bu bayat dosyaları proje kodu sanır. Yorum-kod çelişkisi ayrıca bakımcıyı yanlış yönlendirir.
- **Öneri:** Önce tüm girdileri oku/ayrıştır, sonra retire et; manifesti her dosyadan sonra (append) ya da koşu başında "pending" olarak yaz ve sonda kesinleştir.

### [KRİTİK] `uw decompile`, kullanıcının el ile düzenlediği üretilmiş dosyaları sessizce eziyor ve retire ediyor

- **Kanıt:** Üretilen her dosyanın başlığı "Bu dosya otomatik üretildi; el ile de düzenleyebilirsin" der (`decompile.rs:400` ve `mod.uw` için 1090). Ama `write_text` koşulsuz `std::fs::write` yapar (`decompile.rs:262-263`) ve `retire_previous` manifestteki dosyayı — kullanıcı düzenlemiş olsa bile — siler (`decompile.rs:425-430`).
- **Neden sorun:** "El ile düzenleyebilirsin" vaadi ile ikinci bir `uw decompile` koşusu arasındaki çelişki veri kaybıdır: kullanıcı düzeltmesi yedeklenmeden, uyarılmadan gider.
- **Öneri:** Yazmadan önce mevcut dosyanın içeriğini manifest anındakiyle karşılaştır (hash sakla); değişmişse dur ya da `.bak` bırak. Vaat başlıktaki gibi kalacaksa en azından davranış uyarıya bağlansın.

### [KRİTİK] Kayıt sayılarında baştaki sıfır (`007`, `01.5`) `uw check`'i panic'le düşürüyor — canlı doğrulandı

- **Kanıt:** `crates/uw_decomp/src/records.rs:82` `serde_json::from_str(text).expect("Value::Int / Value::Float hold a decimal number")`. Sayı tanıma (`number_or_ident`, `records.rs:981-1030`) baştaki sıfırı kabul eder; ayrıştırılan değer `records.rs:517`'de `to_json`'a girer. Bağımsız doğrulama: geçici serde testinde `from_str("007") => Err(invalid number)`. Canlı koşu: geçici legacy modunda `troop elite007 like swadian_crossbowman { reserved 007 }` ile `target/debug/uw.exe check <klasör>` çıktısı:
  ```
  thread 'main' panicked at crates\uw_decomp\src\records.rs:82:40:
  Value::Int / Value::Float hold a decimal number: Error("invalid number", line: 1, column: 2)
  exit=101
  ```
- **Neden sorun:** Kullanıcı girdisi (düzenlenmiş bir `.uw` dosyası) derleyici panic'ine yol açıyor; düzgün tanılama mesajı yerine backtrace notuyla çıkış 101. Aynı yol `uw build` ve whole-table yüklemede de `parse_with_blocks` üzerinden açık. `1e999` da aynı `expect`'e çarpar (feature birleşimine bağlı olarak `number out of range`).
- **Öneri:** Ya `number()` JSON dilbilgisini uygulasın (baştaki sıfır yasak, tek başına `0` serbest) ya da `to_json` sayıyı normalize edip parse edemesini hataya çevirsin. `expect` üretim yolunda kalmamalı.

### [ORTA] Legacy checker kapısı `.ok()` zinciriyle sessizce atlanabiliyor

- **Kanıt:** `build.rs:419-422`: `folder(&dir).ok().and_then(|...| check_sources(...).map_err... .ok().map(...))`; `legacy` `None` olursa blok hiç çalışmadan build devam eder (423-433). Yorum (417-418) "zaten `build::run`'da patlamıştı" diyor — ama iki okuma arasında dosya değişebilir, `check_sources` bu sefer atlas'ı `None` ile yeniden çözer (421).
- **Neden sorun:** İkinci okuma IO hatası verirse legacy core-checker kapısı sessizce devre dışı kalır ve mod denetimsiz build edilir. "Zaten patladı" varsayımı yarış durumunda geçersiz.
- **Öneri:** `.ok()` yerine hatayı yüzeye çıkar; en azından uyarı bas. Tek okumayı `Checked` içinden taşı (yorumun kendisi de bunu "later cleanup" diye not etmiş).

### [ORTA] Whole-table build yolu (`build_project`) SAL-E04 kapısını hiç çalıştırmıyor

- **Kanıt:** `crates/uw_cli/src/build_project.rs:1290`'da `save_kept_order` koşulsuz çağrılır; `rg sal_e04 crates/uw_cli/src` yalnız `build.rs`'de çağrı bulur (410, 545, 837-858), `build_project.rs`'de yok.
- **Neden sorun:** Whole-table projede `variables.txt`/`quick_strings.txt` yeniden numaralandırma kaydedilmiş oyunları kırabilir; legacy/core yolundaki "KAYIT KIRAR" raporu ve kapısı burada sessiz. Aynı mod türüne iki farklı koruma seviyesi.
- **Öneri:** `build_project`'e de snapshot + `sal_e04_report_and_gate` ekle (snapshot `cmd` girişinde).

### [ORTA] `install_languages`, eski `languages/` klasörünü kopya başarılı olmadan siliyor

- **Kanıt:** `build_project.rs:721-726`: `to.exists()` ise `remove_dir_all(&to)`, sonra `copy_languages_filtered`. Kopya yarıda kalırsa kurulu modda dil dosyaları olmaz; hata `build.rs:1317-1340`'ta `fail` olarak döner ama silme geri alınmaz.
- **Neden sorun:** Kaynak (Native/proje) korunduğundan kayıp geri kazanılabilir — ama çalışan kurulum bozulur ve hata mesajı "hiçbir şey kurulmadı" izlenimini yanlış verir (kurulum çoktan yapılmıştı, `build_project.rs:1317-1331`).
- **Öneri:** Filtrelenmiş çıktıyı geçici klasöre yaz, başarıda takas et; ya da önce kopyala-sonra-sil yerine rename.

### [ORTA] `slots.lock` okuyamama hatası `uw check` ve flow'da boş kilit sayılıyor; `flows.lock`'ta doğru yapılıyor

- **Kanıt:** `crates/uw_cli/src/check.rs:346-352`: `Err(_) => SlotLock::new()` — izin hatası, klasör olan dosya, silinmekte olan dosya hepsi "boş kilit". Aynı desen `crates/uw_cli/src/flow_json.rs:532-535`. Karşıt doğru desen: `core_build.rs:759-768` yalnız `NotFound`'u affeder, diğer hataları yüzeyler.
- **Neden sorun:** Bozuk/okunamayan `slots.lock` ile `uw check` "ok: no errors" diyebilir; kullanıcı kilidi sandığı dosyayı koruduğunu sanır. Kendi kod tabanı içinde aynı kilit ailesine iki farklı disiplin.
- **Öneri:** `check.rs` ve `flow_json.rs`'i `flows.lock` desenine çek: `NotFound` → yeni kilit, diğer hatalar → hata.

### [ORTA] Boş klasöre `uw decompile` çıkış kodu 0 ile "başarılı" bitiyor — canlı doğrulandı

- **Kanıt:** Çıkış kararı yalnız `errors.is_empty()`'a bakar (`decompile.rs:1213-1222`); eksik dosyalar `missing` listesine gider, `errors`'a değil (598). `TxtMod::load` hiç hata vermez: `crates/uw_decomp/src/txt/mod.rs:65-73`, `read_lines` hatada `Vec::new()` döner (148-158). Canlı koşu: boş kaynak klasörü + `--out` ile `uw.exe decompile` → `records: 0 in 0 tables`, `exit=0`, çıktıya `mod.uw` + `rawops.json` + rapor yazıldı.
- **Neden sorun:** Yanlış klasör verilen kullanıcı (ya da betik) sessizce boş, geçerli görünen bir proje alır; mod klasörü olmayan yerden decompile "başarılı" sayılır.
- **Öneri:** En azından beklenen dosyalardan hiçbiri yoksa (ya da `scripts.txt`/`menus.txt` gibi zorunlular eksikse) hata ver ve çıkış kodunu başarısız yap.

### [ORTA] Okunamayan `variables.txt`/`quick_strings.txt`, alan adları placeholder'a dönüşerek sessizce kabul ediliyor

- **Kanıt:** `txt/mod.rs:148-158` (`read_lines`: `Err(_) => Vec::new()`) ve 160-189 (`read_quick_strings`: okunamazsa boş liste). Resolution placeholder üretir (`txt/mod.rs:114-134`); decompile bunları yalnız sayar/raporlar (`decompile.rs:1111`, 1164-1171), çıkış koduna katmaz (1213).
- **Neden sorun:** İzin hatası olan tek bir `variables.txt`, çıktıda her `$değişkeni` `$g#n` yapar; komut yine SUCCESS döner. Veri kaybı değil ama sessiz bozulma: kullanıcı çıktıyı gerçek sanıp üzerine çalışabilir.
- **Öneri:** `TxtMod::load` okuma hatalarını (NotFound dışı) Result'a çevirsin; placeholder oranı bir eşiği aşarsa en azından uyarı + çıkış kodu etkisi olsun.

### [ORTA] `uw_emit`, `NewMenu`/`InsertOption`/`ChangeOption` içindeki op'ların sabitleri için başlık import'unu toplamıyor

- **Kanıt:** Header toplama `crates/uw_emit/src/lib.rs:162-185` yalnız `patch.ops` + `NewDialog` satırları + `AppendTriggers`/`NewPresentation` trigger'larını tarar. Oysa bu üç action'ın op'ları action içindedir ve `patch.ops` boştur: `crates/uw_check/src/lib.rs:1630` (`InsertOption`, `ops: Vec::new()`), `:1677` (`ChangeOption`), `:2794` (`NewMenu`'da `enter`+`options`).
- **Neden sorun:** Yeni menünün `enter` bloğu `header_troops` sabiti (ör. `tf_male`) kullanırsa üretken `module_game_menus.py`'de `tf_male` tanımsız kalır; kit Python'da `NameError` verir ve kullanıcıya `build.rs:521-529`'daki genel "this is a uw bug" mesajı gösterilir.
- **Öneri:** Header taramasını bütün `Action` varyantlarının taşıdığı op'lardan yap (ortak bir `all_ops(action)` yardımcısı). `tf_male`'li bir `NewMenu` emit testi ekle (mevcut test `lib.rs:519-554` sabitleri `patch.ops` yolundan geçtiği için bu deliği görmüyor).

### [ORTA] Kilit aile sırası: `flows.lock`, `slots.lock`'tan önce yazılıyor; yorum aksini iddia ediyor ve `first_build` iki kilide bağlı

- **Kanıt:** `core_build.rs:1965-1971`: yorum "a bad flows.lock stops the build with neither lock half-updated" der, ama `update_flows_lock` (içinde `fs::write`, `core_build.rs:1752`) `slots.lock` yazımından (`core_build.rs:2015`) önce çalışır. `first_build` parametresi `old_lock_text.is_none()` ile, yani **slots** kilidinin yokluğundan türetilir (`core_build.rs:1971`) ve flows korumasına beslenir.
- **Neden sorun:** `slots.lock` yazımı başarısız olursa flows yeni, slots eski kalır — yorumun vadettiğinin tersi. `slots.lock` silinmiş + `--relock-native` verilmiş projede flows koruması da sessizce devre dışı kalır.
- **Öneri:** İki kilidi tek "aile yazımı"nda topla (önce ikisini de beside dosyaya yaz, sonra rename); `first_build`'i flows dosyasının kendi varlığından türet.

### [ORTA] Dizin taramada girdi hataları topluca yutuluyor; symlink döngüsü riski de var

- **Kanıt:** `filter_map(|e| e.ok()...)`: `build.rs:127` (mod klasörü), `build.rs:1164` (`lib_files`), `build_project.rs:546`, `coverage.rs:810,841,878`. `collect_uw_files` hem `read_dir` hatasını yutar hem `path.is_dir()` ile symlink'i izler: `crates/uw_decomp/src/project/load.rs:347-356` (aynı kopya `sal_b17_mixed.rs:406-419`). Decompile item shard taraması: `decompile.rs:731-732` (`if let Ok` + `flatten()`).
- **Neden sorun:** Bir alt klasörü okunamayan proje sessizce eksik derlenir; hata ancak dolaylı belirtilerden ("kayıt silinmiş") anlaşılır. Symlink'li klasör döngüsü `collect_uw_files`'ta sonsuz özyinelemeye gider (`assets.rs:153-170` bunu doğru yapmış: `symlink_metadata` ile symlinked dizine inmiyor — ama load tarafı yapmıyor).
- **Öneri:** Entry hatalarını topla ve raporla; `collect_uw_files`'ı `assets::collect` desenine çek (symlink_metadata + visited set).

### [ORTA] `uw_emit::brf_names` (545 satır) üretimde ölü kod; çalışan BRF okuyucu başka yerde, üstelik kopya tipli

- **Kanıt:** `rg "uw_emit::brf_names|brf_names::" crates` üretim çağıranı bulamadı; yalnız kendi testleri kullanıyor. `crates/uw_cli/src/assets.rs:221-224`'te lokal bir `BrfNames` struct'ı ve `assets.rs:240-253`'te `uw_studio::brf::parse_brf` sarmalayıcısı var. Üstelik `brf_names.rs:26-27`'deki "integrator wire point: add `pub mod brf_names`" notu eskimiş; `lib.rs:8`'de mod çoktan tanımlı.
- **Neden sorun:** İki BRF okuyucu = iki hata mesajı dili, iki davranış seti; biri ölü. Bakımcı hangisinin bağlanacağını bilemez.
- **Öneri:** Ya `assets.rs`'i `uw_emit::brf_names`'e bağla ve lokal kopyayı sil, ya da altın dosyalı okuyucuyu arşive al. Eski integrator notunu sil.

### [ORTA] `uw.lock` yükleme mantığı iki kez yazılmış ve eksik kayıt semantiği farklılaşmış

- **Kanıt:** `crates/uw_decomp/src/project/load.rs:224-301` ile `crates/uw_decomp/src/project/sal_b17_mixed.rs:312-395` aynı sıralama/dedup iskeleti; `sal_b17_mixed.rs:404-405` bunu açıkça itiraf eder ("copy of `load.rs::collect_uw_files`"). Kopyalar çoktan ayrılmış: eksik kayıtta `load.rs:246-251` hata ("kayıt silinmiş") verirken `sal_b17_mixed.rs:333-345` Native değerini sessizce yerine koyar.
- **Neden sorun:** Aynı `uw.lock`'a iki farklı okuyucu = iki farklı mod davranışı; düzeltmelerden biri diğerine taşınmazsa sapma büyür.
- **Öneri:** Sıralama çekirdeğini tek fonksiyona al, eksik-kayıt politikasını parametre yap.

### [KÜÇÜK] `uw coverage`: tablo hücresi kanıtı yalnız dosya adına bakıyor; komut her durumda SUCCESS dönüyor

- **Kanıt:** `crates/uw_cli/src/coverage.rs:527-532`: `Cell::Table` kanıtı, `expected` içinde dosya adı var mı diye bakar; içerik hiç denetlenmez. Named kanıt da ham metinde whole-word arar (534-539, `mentions` 773-785), yorum satırındaki isim de sayar. Çıkış kodu her zaman SUCCESS (239); varsayılan core-golden klasörü yoksa sessizce boş sayılır (195-203).
- **Neden sorun:** Ölçüm şişebilir (boş `module_parties.py` bile beş hücreyi doldurur) ve CI bunu kapı olarak kullanamaz. Belge (1-16) kanıt tanımını iddialı anlatıyor.
- **Öneri:** Tablo kanıtında dosyada ilgili op/fonksiyon çağrısı ara; `--strict` altında unproven tag'lerde FAIL ver.

### [KÜÇÜK] Zaferi yanlış yerde arayan hata mesajları: belirsiz kayıt ve `#0`

- **Kanıt:** `crates/uw_record_patch/src/lib.rs:253-259` ve `:328-334`: aynı isim birden çok kez varsa (occurrence verilmeden) ya da `#0` yazılırsa mesaj "the atlas has no troop 'x'" olur — kayıt vardır, belirsizdir. `#0` parse'tan geçer (`:235`), sonra `None`'a düşer (`:255`). İki fonksiyonun çözüm kodu da satır satır aynı (232-259 / 307-334).
- **Neden sorun:** Kullanıcı olmayan kaydı aramak yerine `#n` eklemesi gerekirken "yok" mesajı onu yanlış yola sokar.
- **Öneri:** `hits.len()` sayısını ve occurrence listesini mesaja koy; `#0`'ı parse anında "bad occurrence" yap. Çözüm yardımcısını tek fonksiyonda topla.

### [KÜÇÜK] `apply_record_fields` ilk alanda duruyor; çağıran taraf çoklu hata/birleştirme bekler gibi yazılmış

- **Kanıt:** `uw_record_patch/src/lib.rs:104-192`: her hata dalı `return None` ile çıkar. Çağıranlar `patch_record_entry:269-270` / `patch_new_record:344-345` tek hatayı `join("\n")` ile basar — aslında her zaman tek satır.
- **Neden sorun:** Kullanıcı alan alan düzeltip yeniden koşar; ayrıca "çoklu hata" tasarımı (errors Vec + join) ölü görünüm veriyor.
- **Öneri:** Ya devam et-biriktir yap, ya join'i ve Vec'i tek hataya indirip dokümanı düzelt.

### [KÜÇÜK] `install()`, mod adını kendi içinde doğrulamıyor; güvenlik çağıranların disiplinine emanet

- **Kanıt:** `build.rs:1094-1102`: yalnız `native` eşitliği denetlenir; `modules.join(name)` ile `name = "../..."` yol dışına çıkar. Doğrulama çağıranlarda: legacy `build.rs:211-212`, whole-table `build_project.rs:1185-1186`, core yolunda `mod_name` sanitize eder (`core_build.rs:314-317`).
- **Neden sorun:** `pub fn install` ileride başka çağıran alırsa traversal + marker'lı klasör silme birleşir. Şimdilik çağıranlar koruyor; mesele savunma derinliği.
- **Öneri:** `install` girişinde ad kuralını (`[A-Za-z0-9_]+`, `native` değil) tekrarla.

### [KÜÇÜK] Argüman ayrıştırma komutlar arası tutarsız

- **Kanıt:** `check.rs:36-44`: ilk argüman `--bogus` olsa bile (42: `_ if dir.is_none()`) klasör sayılır. `decompile.rs:124` bilinmeyen `-` argümanını reddeder. `coverage.rs:181-186` yinelenen flag'leri sessizce ezer; `check.rs:38-41` de öyle.
- **Neden sorun:** Aynı CLI ailesinde üç farklı disiplin; yazım hatası (`--jsoon`) check'te klasör adı olarak sessizce yanlış yere gider.
- **Öneri:** Ortak küçük argüman çözümleyici: bilinmeyen flag her komutta reddedilsin, yinelenen değerli flag uyarı üretsin.

### [KÜÇÜK] `--json` konumları komut içinde tutarsız: `end_column: 1000` sihirli sayısı vs gerçek sütun

- **Kanıt:** `check.rs:67`, `:441` ve `:304-306` başarısızlıklarda `end_column: 1000` basar; `project_problem` aynı dosyada `end_column: column` kullanır (470-473). `project_line` (`check.rs:484`) `line 0`'ı kabul eder, oysa dosya başı (18) "1-based" der.
- **Neden sorun:** Editor squiggle'ları 1000. sütuna uzar; line 0 tüketicileri şaşırtır.
- **Öneri:** Bilinmeyen konumda `end == start` kullan; satır/sütun parse'ında 0'ı 1'e kenetle.

### [KÜÇÜK] `check_project`'te her hata için tüm `.uw` ağacı yeniden yürünüyor

- **Kanıt:** `project_problem` (`check.rs:454-455`) her çağrıda `uw_files(dir)` çağırır; o da özyinelemeli yürüyüş yapar (639-655) ve `path.is_dir()` ile symlink izler. Hata listesi büyükse maliyet hata×dosya olur ve symlink döngüsü burada da stack taşırır (yukarıdaki ORTA ile aynı kök).
- **Neden sorun:** Performans tuzağı (büyük projede gözle görülür) + aynı symlink riski.
- **Öneri:** Dosya listesini bir kez hesaplayıp parametre geç.

### [KÜÇÜK] SAL-E04 TOML karşılaştırması yinelenen anahtarları sessizce eziyor

- **Kanıt:** `build.rs:656-675` `sal_e04_toml_entries` `BTreeMap::insert` kullanır (671); kilit dosyasında aynı `section.key` iki kez yazılmışsa ilki görünmez olur.
- **Neden sorun:** Bozuk/el ile düzenlenmiş kilitte kırıcı değişiklik gizlenebilir. Etki, kilitlerin zaten yazılmış olmasının yanında küçük; ama kapı mantığında kör nokta.
- **Öneri:** Yinelenen anahtarda breaking üret ya da son değeri değil ilk çakışmayı raporla.

### [KÜÇÜK] `check_core`'da lowering hataya düşerse uyarıları düşürüyor

- **Kanıt:** `check.rs:353-359`: `Err(errors) => (errors, Vec::new())` — lowering uyarıları kaybolur, yalnız checker uyarıları kalır.
- **Neden sorun:** Hata varken uyarıların gitmesi bilgi kaybı; kullanıcı önce hatayı düzeltip uyarıları sonra yeniden görür.
- **Öneri:** `lower_project` Err tipine uyarıları da taşı ya da uyarıları hata kolunda da topla.

### [KÜÇÜK] (şüphe) Decompile retire, `out` içi junction/symlink üzerinden dış dosyayı silebilir

- **Kanıt:** `decompile.rs:420-431`: kaçış denetimi yalnız sözlüksel bileşenlere bakar (`ParentDir`/`RootDir`/`Prefix`); `out` içindeki bir junction'ı izlemez, `target.is_file()` symlink'i izler ve `remove_file` hedefi siler. Mevcut test (1440-1456) yalnız `../escape.uw` sözlüksel kaçışını denetler.
- **Neden sorun:** Manifest'i eliyle düzenleyen ya da `out`'a junction koyan biri, araç dışı dosyaları sildirebilir. Senaryo test edilmemiş — şüphe olarak işaretliyorum, canlı koşmadım.
- **Öneri:** Hedefi `canonicalize` edip `out` altında olduğunu doğrula (yoksa retire'ı atla + uyar).

### [KÜÇÜK] (şüphe) `TxtMod` okumalarında boyut sınırı yok; dev `.txt` dosyası belleği şişirir

- **Kanıt:** `txt/mod.rs:140-141` `std::fs::read(path)` sınırsız; decompile bunu 29 dosyada yapar (`decompile.rs:593-601`). BRF tarafı 256 MB sınır koyar (`uw_emit/src/brf_names.rs:31,79-85`) ama txt tarafında muadili yok.
- **Neden sorun:** Bozuk/devasa bir mod klasörü decompile'da OOM'a gidebilir. Gerçekçi mod klasörlerinde olasılık düşük — şüphe.
- **Öneri:** `read_txt`'e makul bir üst sınır (ör. BRF limitiyle aynı) + hata mesajı.

### [NOT] Dökümantasyon-kod çelişkileri (küçük ama bakımı yavaşlatır)

- `uw_emit/src/lib.rs:5-6`: "Faz 1 note: there are no new entries yet" — oysa `NewRecord`, `NewMenu`, `NewDialog` emit'i `lib.rs:256-385`'te tam mevcut.
- `uw_decomp/src/records.rs:53`: "`arbitrary_precision` keeps the digits" — `uw_decomp/Cargo.toml` serde_json feature'sız; doğruluk, feature birleşiminin `uw_atlas` üzerinden gelmesine bağlı. Çalışma alanında tutuyor ama kırılgan bir varsayım; yorum bunu söylemeli.
- `check.rs` legacy `mod` adı: aynı isim birden çok dosyada serbest (`lib.rs:2332-2341` uw_check), oysa yardım metni "name the mod in one file only" der.
- `brf_names.rs:26-27` integrator notu eskimiş (yukarıda).

### [NOT] Test boşlukları (ölçülmüş sayılarla)

- `uw_record_patch` toplam 4 test (src 3 + tests 1); belirsiz isim / `#0` / `id` alanı reddi dalları için test yok (`rg` ile teyit: `lib.rs:232-259,307-334` dallarına dokunan test bulunamadı).
- `uw_emit` header-scan deliği için test yok (yukarıdaki ORTA bulgu; mevcut `tf_male` testi yalnız `patch.ops` yolunu kapsar, `lib.rs:519-554`).
- `decompile` için retire'in yarıda kalan koşu / bozuk manifest senaryosu testi yok; mevcut test yalnız sözlüksel kaçışı denetler (`decompile.rs:1440-1456`).
- `install` için yarım kopya senaryosu testi yok; mevcut testler yalnız başarı + marker + `native` reddini kapsar (`build.rs:1241-1263`).
- `view.rs`, `easy.rs`, `effects.rs` dosyalarında birim testi yok (dosya içi `#[test]` taraması); view için `tests/view_*.rs` var, o yüzden boşluk iddiası yalnız bu üç dosyayla sınırlı — ayrıca denetlenmedi, şüphe değil, yalnız not.

---

## Temiz çıkan alanlar

- **Saflık:** `uw_check`, `uw_record_patch`, `uw_emit`'te dosya sistemi yazımı yok (`rg "fs::write|fs::remove|remove_file"` bu üç pakette eşleşmesiz); `uw_emit` başlığı "Pure: no I/O" der ve tutarlıdır (`lib.rs:3`).
- **`rename_module` özeni:** `ProjectLock` + `create_new` + `sync_all` + rollback'li taşıma (`core_build.rs:991-1041`, `1099-1202`) — CLI hattındaki en sağlam akış; desen olarak diğer akışlara taşınmalı.
- **`assets.lock` yazımı:** beside dosya + rename, var olan beside'da reddetme (`assets.rs:1076-1092`); `sync_all` eksikliği dışında doğru desen. (Aynı dosyada `sal_d01_load_lock` okunamayan kilidi "boş kilit" saymaz, hata verir: `assets.rs:1054-1069` — `slots.lock` okumalarının yapması gereken bu.)
- **BRF okuyucu sağlamlığı:** Her sayaçta remaining-byte kontrolü, rgltag uzunluğunun kalan bayta bakarak reddi, negatif triangle sayacına özel hata, 256 MB üst sınırı, composite derinlik sınırı (`brf_names.rs:31,176-219,317-324,331-337`). (Sorun okuyucunun varlığı değil, bağlanmamış olması.)
- **TXT ayrıştırıcı token kontrolleri:** troops 10 token (`records_b.rs:380-385`), scripts 2 token (`scripts.rs:94-99`), menus üstbilgisi `collect::<Result>` ile 3 alan garantisi (`menus.rs:264-272`), presentations sabit 2 skalere güvenli indeks (`presentations.rs:241-251`).
- **Derinlik korumaları:** `uw_check` `MAX_WALK_DEPTH=1024` (`lib.rs:99`), decompile `MAX_STRUCTURED_DEPTH=90` (`decompile.rs:27`), records `MAX_VALUE_DEPTH=256` (`records.rs:720`) — crafted girdilerde stack taşması yerine tanılama.
- **Marker disiplininin varlığı:** `.uw-mod`/overlay marker'ı olmadan silmeyi reddetme (`build.rs:1067-1077`, `1103-1109`) ve boş klasöre `export` reddi (`project/mod.rs:70-78`) doğru yönde; sorun bu korumanın "silmeden önce başarıyı garantile" kısmının eksik olması.
- **`catalog_long` panic'i çalışma anı değil:** `uw_check/src/lib.rs:32-54` ve `uw_record_patch/src/lib.rs:26-48` `const fn` içinde; eksik katalog girdisi derleme hatası verir, koşu anı panic'i üretmez.
- **Symlink'li dizine inmeme (bir yerde doğru):** `assets::collect` `symlink_metadata` kullanır ve döngü kuramaz (`assets.rs:153-170`) — `collect_uw_files` kopyalarının da bunu yapması gerekirdi.
- **Kayıt geri-okuma doğrulaması:** `apply_record_fields` her alandan sonra kaydı geri okuyup şekil karşılaştırması yapar (`uw_record_patch/src/lib.rs:169-192`); erken dönüş eleştirisi dışında bu disiplin doğru.
