# Otomatik oyun testi: yapay zekâ oyunu kendisi nasıl dener?

Durum: araştırma (2026-12-06). Kanıt etiketleri: [KOD] = klasörde okundu, [RAPOR] = `yardimciolabilir/_raporlar` özeti, [BİLİNEN] = topluluk bilgisi, **bu projede doğrulanmadı**, [DENEY] = oyunda denenmedi, öneri.
Sorun: oyunu yalnız sahibi oynayabiliyor; derlenen özellikler denenmeden birikiyor. Hedef: sahibi olmadan "derle, oyunu aç, kodu koştur, sonucu oku".

## 1. Klasördeki depolar (`yardimciolabilir/`)

Hiçbir `.exe`/`.bat` çalıştırılmadı; yalnız okundu. Lisansların kaynağı: `_raporlar/sentez/01-lisans-ve-guvenlik-matrisi.md`.

| Depo | Ne | Lisans | Bize yararı |
|---|---|---|---|
| `warband-launcher-kit` | C# başlatıcı | Apache-2.0 | **Yüksek (a).** Modu Windows kayıt defterinden seçiyor: `HKCU\Software\MountAndBladeWarbandKeys\last_module_warband`. Açılış penceresinin (`#32770`) Play düğmesine (kimlik 1029) mesaj gönderip menüyü atlıyor. `rgl_config.txt` ayar adları da burada (`start_windowed`, `cheat_mode`, `enable_edit_mode`). Fikir/kalıp alınır; kod temiz yeniden yazılır (zaman aşımı yok, yedek yok, `cheat_mode` bug'ı var). |
| `warbend` | Python 2 `.sav` okuyucu/yazıcı, Native slot haritası | MIT | **Yüksek (c).** Kayıt dosyasını sembolik adlarla okur: oyun sonrası "şu parti/slot/değişken şu değerde mi" denetimi. Rust'a uyarlanabilir (MIT bildirimiyle). 1.174'te doğrulanmadı [RAPOR]. |
| `decomp` | C# `.txt` -> `.py` ters derleyici | GPLv3 | Orta (c). Kod alınamaz; yalnız fikir. Bizde `uw_decomp` sandığı zaten var. |
| `module-system-plus-plus` | C++ ve Python 3 MS derleyicisi | Apache-2.0 | Düşük (d). Op yorumlayıcısı değil, yazıcı. Oyunsuz doğrulamaya katkısı yok. |
| `WSE2-Releases` | Kapalı ikili motor uzantısı (dedicated sunucular dahil) | lisanssız, kapalı | **Yararlı ama yasal sınır var (b, e).** Oyun içinden dosya/HTTP çıktısı, ekran görüntüsü (`make_screenshot` 3032), sunucu konsol komutu, HotReload (4700-4703), Lua. Ürüne bağlanamaz, ikili dağıtılmaz, repoya girmez; yalnız isteğe bağlı yerel test aracı. Kendi `.bat`'ları: `mb_warband_wse2.exe --module Native --no-intro`; dedicated: `--config-path server_config.ini -r Native.txt --module Native` (WSE2 exe'si; vanilla ile aynı olduğu doğrulanmadı). |
| `header_operations` (Lav) | Op sözlüğü | lisanssız | Düşük. Yalnız op bilgisi. |
| `Scrubbed Module System` | Boş iskelet MS | TaleWorlds türevi | Düşük. "En az dosyayla açılan mod" fikri. |
| `Modular Project` (Computica v90) | Büyük mod, `doctor.py`, TICK_BUS | lisanssız | Orta (b). Denetim betikleri fikri. |
| `MNBTool` | Android araçları | lisanssız | Yok. |
| `MB-Warband-Parser` | 14 satır `|` ayırıcı | MIT | Yok. |
| `Morghs editor` | Kapalı `.exe`, zararlı yazılım uyarısı | kapalı | **Çalıştırılmaz.** Yok. |

Not: hiçbiri **işlem yorumlayıcısı (VM)** içermiyor (d). Çevrimdışı op simülasyonu sıfırdan yazılır (`uw_sim`, ROADMAP B0).

## 2. warband-opensource-mods içindeki kalıplar

17 modun betiklerinde `display_log_message` ile "@DEBUG: ..." satırları (çoğu yorum satırı) ve `cheat_mode` kapılı debug menüleri geçiyor. Kendiliğinden koşan oyun içi sınav düzeneği **yok**: kalıp "elle bas, ekranda gör". Bizim modumuz bu iki aracı (`display_log_message`, kapılı menü) kendi test kodunda kullanır; yeni bir şey gerekmez.

## 3. Motor gerçekleri

- **Menü atlama.** Vanilla `mb_warband.exe`'nin komut satırıyla modül seçtiği doğrulanmadı [BİLİNEN: mod seçimi başlatıcıdan]. Kanıtlı yol: kayıt defteri `last_module_warband` + başlatıcı Play düğmesine (1029) mesaj [KOD, launcher-kit]. `Documents\Mount&Blade Warband\rgl_config.txt` anahtarları: `start_windowed`, `show_framerate`, `cheat_mode` [KOD].
- **Kayıt yükleme / hızlı savaş.** Komut satırıyla kayıt yükleme bilinmiyor. Daha sağlam: test modunun ilk menüsü/tetiği sınavı kendiliğinden başlatır [DENEY].
- **Betik hatası günlüğü.** `rgl_log.txt` Warband klasöründe; biçim A1.4 `examples/log_probe` ile gerçek veri bekliyor (CHECKUP). `uw log` (`crates/uw_cli/src/log.rs`) hazır, fixture doğrulanmadı.
- **Dedicated (başsız) sunucu.** `mb_warband_dedicated.exe` çoklu oyunculu modül yükler [BİLİNEN: `-r config -m Modül`], grafiksizdir ve **çoklu oyunculu görev betiklerini** çalıştırır. Kampanya haritası, menüler ve tek oyunculu `game_*` kancalarının çoğu orada yok. Yani kampanya özelliklerini sınamaya yetmez; saf ajan/görev mantığını başsız koşturmak mümkün olabilir [DENEY].
- **Sonuç çıkışı.** Vanilla'da betikten dosyaya yazma op'u yok. Kanallar: (1) `rgl_log.txt`, (2) dedicated sunucu konsolu, (3) ekran görüntüsü, (4) `.sav` (warbend şemasıyla okunur). Kasıtlı hata satırı (ör. var olmayan betik çağrısı) etiketli bir "çıktı kanalı" olarak kullanılabilir [DENEY]: kirli ama vanilla'da tek yol.

## 4. Önerilen hat ("yapay zekâ oyunu kendisi dener")

1. `uw build` test modunu derler; sınav kodu `features/*.uw` içinde, her sınav bitince bir imza satırı üretir (kasıtlı hata ya da `display_log_message`).
2. `uw run` (yeni): `last_module_warband` değerini yedekleyip test moduna ayarlar, oyunu başlatır, Play düğmesine zaman aşımlı mesaj yollar.
3. Test modunun açılış menüsü/tetiği sınavı kendiliğinden koşturur; tuşa basmak gerekmez.
4. Ajan `rgl_log.txt`'i `uw log` ile okur, imzaları ve hataları `dosya:satır`a eşler; yeşil/kırmızı rapor.
5. İsteğe bağlı: ekran görüntüsü (bilgisayar kontrolü) ya da oyun sonunda `.sav`'ı Rust'ta okuyup değerleri denetle.
6. Paralel, oyunsuz katman: `uw_sim` ile aynı sınavlar çevrimdışı; oyun yalnız son doğrulama.

## 5. Seçenekler (sıralı)

| # | Seçenek | Emek | Kapsar | Risk |
|---|---|---|---|---|
| 1 | `uw run`: kayıt defteri + Play mesajı + otomatik sınav + `uw log` | 1-2 gün | kampanya, menü, tüm betik hataları | Pencere kimliği sürüme göre değişebilir; oyun makineyi meşgul eder. |
| 2 | Bilgisayar kontrolü (ekran + fare/klavye) ile ajan oynar | 2-4 gün | görsel/giriş akışları | Yavaş, kırılgan; yalnız 1'in kapsamadığı yerde. |
| 3 | `.sav` okuyucu (warbend şeması, Rust) | 3-5 gün | kalıcı durum (slot, değişken, parti) | Şema 1.174'te doğrulanmadı; yalnız okuma. |
| 4 | Dedicated sunucuda başsız MP görev testi | 2-3 gün + deney | yalnız MP görev mantığı | Kampanyayı sınamaz; belirsiz. |
| 5 | `uw_sim` op yorumlayıcısı | 2-3 hafta | salt-mantık betikleri, oyunsuz | Motorla birebir olmaz; ROADMAP B0'da var. |
| 6 | WSE2 ile dosya/ekran görüntüsü çıkışı | 1 gün | çıktı kanalı | Kapalı ikili, lisanssız; yalnız yerel yardımcı. |

Öneri: **1, sonra 3, sonra 5**; 2 ve 6 gerektiğinde.

## 6. İlk küçük deney (yarım gün)

`examples/log_probe` hazır. Bir PowerShell betiğiyle: (a) `last_module_warband` değerini yedekleyip log_probe moduna ayarla, (b) `mb_warband.exe`'yi başlat ve Play mesajını gönder, (c) 30 sn sonra süreci kapat, (d) anahtarı eski değerine döndür, (e) `rgl_log.txt`'in güncellendiğini ve hata satırı biçimini al. Bu, A1.4'ü ve "komut satırı gerekmeden kendi kendine açılış" varsayımını birlikte kanıtlar. Başarı ölçüsü: sahibi dokunmadan `rgl_log.txt` güncel ve `log_probe` hatasını içeriyor.

## 7. Riskler

Kayıt defteri anahtarını bozmak (yedek + geri yükleme şart); oyun penceresi başka işi bölebilir; `rgl_log` biçimi ve yeniden yazma davranışı doğrulanmadı; Steam sürümünde başlatıcı penceresi farklı olabilir; WSE2 ve Morgh editor ikilileri çalıştırılmaz/dağıtılmaz; üçüncü taraf kod kopyalanmaz (yalnız MIT/Apache fikri, bildirimle).
