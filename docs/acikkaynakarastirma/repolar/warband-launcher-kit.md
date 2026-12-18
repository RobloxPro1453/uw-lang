# cuellius/warband-launcher-kit

> **Özet:** Mount & Blade: Warband için C# WPF masaüstü başlatıcı kiti; `ILoader`/`LoaderBase` soyutlaması, doğrudan `mb_warband.exe` ve `WSELoader.exe --path` başlatma denemeleri, `rgl_config.txt` onay kutulu düzenleyici ve kayıt defteri anahtarları içerir. 2018'den kalma, 6 commit, test/README'si yok ve birkaç ciddi kod hatası var; UW Studio "Oyna" paneli için yalnız **tasarım/sözleşme referansı** (P1), kodu doğrudan kullanılmaz.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/cuellius/warband-launcher-kit> |
| Son commit | 2018-01-26, `b7a81f8` (GitHub API `pushed_at=2018-01-26T19:12:21Z`, `commits` Link son sayfa=6, `archived=false`, `stars=0`, `forks=4`, `default_branch=master`; klon `git log -1`: `2018-01-26 22:12:20 +0300`, yazar Jan, "Add files via upload"; erişim 2026-12-18) |
| Lisans | Apache-2.0 — `LICENSE` 201 satırlık Apache License 2.0 tam metni; GitHub API `license.spdx_id=Apache-2.0` |
| Klon | `_yerel/acikkaynakarastirma/repolar/warband-launcher-kit/` — SHA `b7a81f8d3a9f8cedc009ca6a6074b2ac6009a5db` (`git log -1`; `git clone --depth 1`) |
| Dil / boyut | C# (WPF, .NET Framework 4.6.1: `Launcher.csproj:11`, `AllowUnsafeBlocks=true` `:26`) + XAML; 28 dosya, 1,57 MB (çoğu `Fonts/` + `Images/`); elle yazılmış ~530 satır C# + iki XAML pencere |
| Öncelik | **P1** — v0.5 Studio "Oyna"/paketleme için başlatma stratejisi, `rgl_config.txt` anahtarları ve kayıt defteri keşfi referansı; kod eski/hatalı, yalnız fikir alınır |

## Ne yapar (kanıtlı)

- **Başlatıcı soyutlaması:** `ILoader` tek metot `LoadGame()` (`ILoader.cs:3-6`); `LoaderBase` (`LoaderBase.cs:8-77`) ortak işleri toplar:
  - `SetActiveMod(string mod)`: `HKCU\Software\MountAndBladeWarbandKeys` altında `last_module_warband` dize değerini yazar (`LoaderBase.cs:10-15`).
  - `FindWarbandPath`: önce başlatıcının yanındaki `mb_warband.exe`'ye bakar, sonra `HKLM\SOFTWARE\Mount&Blade Warband` altında varsayılan değer ve `Install_Path` değerini dener (`:56-74`).
  - `PushPlayButton`: `FindWindow("#32770", "Mount&Blade Warband")` penceresini ve `GetDlgItem(hDialog, 1029)` oynat düğmesini bekleyip `WM_LBUTTONDOWN`/`WM_LBUTTONUP` gönderir (`:39-54`; `:36` yorumu "1040 is fake play button idc").
- **Doğrudan başlatma (`WarbandLoader`):** `LoadGame()` `SetActiveMod("Native")` der (sabit; `WarbandLoader.cs:103`), kendi exe dizinini `GetModuleFileName` + `PathRemoveFileSpec` ile bulur, `CreateProcess(warbandPath, ..., HIGH_PRIORITY_CLASS)` çağırır, `WaitForInputIdle` sonrası `PushPlayButton` yapar (`:101-135`). `STARTUPINFO.cb` atanmıyor (`:118-121`) — Win32 `CreateProcess` için zorunlu alandır; bu hâliyle başlatmanın hata vermesi kuvvetle muhtemeldir (çalıştırılıp doğrulanmadı).
- **WSE başlatma (`WseLoader`):** `SetActiveMod("Native")` (`WseLoader.cs:107`), exe yanında veya Warband dizininde `WSELoader.exe` arar (`:122-130`, `//TODO: Download WSE` `:128`), `\"<WSELoader.exe>\" --path \"<mb_warband.exe>\"` komut satırını kurar (`:133-135`) ve `CreateProcess` çağırır (`:137-138`). Ancak P/Invoke imzasında ikinci parametre `IntPtr lpCommandLine` (`:47-57`) iken `string cmdLineArgs` geçilir (`:137`); bu C# derleme hatası verir (çalıştırılmadı, kod incelemesi). `AllocConsole` P/Invoke'u (`:98-100`) kullanılmaz.
- **WSE seçimi ölü kod:** `MainWindow.xaml.cs:8` `private readonly bool WSE = false;` sabittir; `Play` tıklanınca yalnız `WSE ? new WseLoader() : (ILoader)new WarbandLoader()` çalışır (`:20-25`), yani arayüzden WSE'ye geçiş yoktur. `Configure` düğmesi `ConfigurationWindow`'u açar (`:32-35`).
- **`rgl_config.txt` düzenleyici:** `%userprofile%\Documents\Mount&Blade Warband\rgl_config.txt` okunur; boş satırlar atılır, `=` ile ikiye bölünüp sözlüğe alınır (`ConfigurationWindow.xaml.cs:15-25`). Kaydetme sözlüğü `anahtar = değer` + boş satır olarak yeniden yazar; yorumları, sırayı ve bilinmeyen biçimi korumaz (`:27-36`). 12 onay kutusu (`ConfigurationWindow.xaml:62-76`) şu anahtarlara bağlanır (`ConfigurationWindow.xaml.cs:71-82`): Hide Blood ↔ `enable_blood` (ters mantık), Enable Cheats ↔ `cheat_mode`, Enable Sound Variation ↔ `cheat_mode` (**hata**, aynı anahtar; `:73`), Disable Music ↔ `disable_music`, Disable Sound ↔ `disable_sound`, Edit Mode ↔ `enable_edit_mode`, Single Thread ↔ `force_single_threading`, Pixel Shaders ↔ `use_pixel_shaders`, Windowed ↔ `start_windowed`, Show Framerate ↔ `show_framerate`, Force VSync ↔ `force_vsync`, Load Textures on Demand ↔ `use_ondemand_textures_` (sondaki `_` muhtemelen yazım hatası; `:82`). `Bind*` çağrılarındaki `_config[configKey]` (`:41`, `:55`) dosyada beklenen anahtar yoksa `KeyNotFoundException` atar; `SaveRglConfig` yalnız sözlükteki anahtarları yazar.
- **Arayüz:** `MainWindow.xaml` 800×565, çerçevesiz/şeffaf pencere, `Images/background.png`, `logo.png`, `mod_image.png` ve `Fonts/Mordred*.ttf`; düğmeler Play / Configure / Cancel (`MainWindow.xaml:8-55`). `ConfigurationWindow.xaml` aynı görsel dili kullanır.
- **Yoklar:** README, test, CI, lisans başlıkları dışında doküman yoktur; son commit "Add files via upload" ile tek seferde yüklenmiş izlenimi verir. `RegUtils.cs:7-19` kayıt defteri okumasını hatayı yutup `""` dönecek şekilde sarmalar.

## Lisans ve kod alınabilir mi

- **Kod alınabilir (Apache-2.0), ancak önerilmez.** `LICENSE` Apache 2.0 tam metnidir; API `Apache-2.0` doğrular. Kod kopyalanırsa telif + lisans bildirimi ve değiştirilmiş dosyalarda değişiklik belirtilmesi gerekir (`NOTICE` yok). Kod C# WPF/.NET Framework 4.6.1'dir; UW Studio Tauri/TypeScript + Rust olduğundan doğrudan alınamaz, sıfırdan Rust/TS yazmak zaten daha kısa ve doğrudur.
- **Görsel ve font varlıkları kapsam dışı risklidir:** `Fonts/Mordred.ttf`, `Mordred-Bold.ttf` ve `Images/*.png` için kaynak/lisans bilgisi repoda yoktur; Apache LICENSE deponun kendi telifli işini kapsar, üçüncü taraf font/görselleri kapsadığı varsayılamaz. Bu dosyalar UW'ye alınmamalıdır.
- Fikirler (kayıt defteri anahtar adları, `rgl_config` anahtar listesi, loader arayüzü) lisans kaydı gerektirmeden yeniden ifade edilebilir; kod satırları kopyalanmaz.

## UW'ye somut kazanç

- **Studio "Oyna" paneli (`studio/src/panels/play/index.tsx`) için başlatma stratejisi:** Panel şu an `api.launchExe(exe, args, cwd)` ile doğrudan exe başlatır (`index.tsx:654-712`), varsayılan exe yolu yer tutucudur (`:30-31`), `-mod` ve `rgl_log.txt` izlenir (`:1-22`). Eksikler: (1) WSE/WSE2 başlatma yolu (`WSELoader.exe --path "<mb_warband.exe>"`) yok, (2) `ILoader` benzeri takılabilir başlatma stratejisi yok, (3) `rgl_config.txt` oyun ayarları arayüzü yok. Kit bu üçü için küçük bir kavram kanıtıdır: Rust tarafında `enum LaunchStrategy { Direct, Wse { loader_path } }` ve WSELoader varlık/uyum kontrolü; WSE2'nin güncel başlatma biçimi ayrıca doğrulanmalıdır (bu kit 2018 WSE dönemine aittir).
- **Oyun ayarları (rgl_config) bölümü:** 12 anahtarlık liste (`enable_blood`, `cheat_mode`, `disable_music`, `disable_sound`, `enable_edit_mode`, `force_single_threading`, `use_pixel_shaders`, `start_windowed`, `show_framerate`, `force_vsync`, `use_ondemand_textures`, muhtemelen `enable_sound_variation`) Studio'da "Oyun Ayarları" bölümüne örnek olabilir. UW tarafı kitin hatalarını tekrarlamamalı: dosyayı satır satır okuyup yorumları/bilinmeyen anahtarları korumalı, eksik anahtarı güvenle eklemeli, `Documents` klasörünü bilinen klasör API'siyle bulmalı (Türkçe/OneDrive yolları), `cheat_mode` çift bağlamayı ve sondaki `_` hatasını düzeltmelidir. Anahtar adları gerçek bir `rgl_config.txt` ile doğrulanmalıdır (bu raporda yalnız kod kanıtı var).
- **Kurulum keşfi:** `HKCU\Software\MountAndBladeWarbandKeys\last_module_warband` ve `HKLM\SOFTWARE\Mount&Blade Warband` (`Install_Path`) referanstır; Studio'da exe yolu şu an localStorage'dadır. Otomatik algılama için Steam kütüphane klasörleri + kayıt defteri (32/64-bit görünümü `WOW6432Node` dâhil) birleştirilebilir. Aktif modu değiştirmek için kayıt defterine yazmak yerine `-mod <ad>` argümanı tercih edilmelidir; kayıt defteri yazımı oyunun son seçilen modunu kalıcı değiştirir.
- **Paketleme/dağıtım:** README'siz bu küçük kit, kullanıcıya "çift tıkla başlat" kısayolu/launcher üretme fikri verir; UW `uw build --install` sonrası "Oyna" paneli zaten benzer akışı sunar, eksik yalnız WSE seçeneği ve ayarlar bölümüdür.

## Maliyet (gün)

- **Referans okuma + Studio için tasarım listesi: 0,5 gün** — başlatma stratejisi, rgl_config anahtar listesi, kayıt defteri keşfi; kod alınmaz.
- **Studio Play paneline Direct/WSE seçimi + rgl_config ayar bölümü (sıfırdan Rust/TS): 1-2 gün** — WSE2 başlatma biçiminin gerçek oyun/loader ile doğrulanması ve Tauri tarafında `launchExe` argümanları dâhil; oyun deneyi 0,5 gün.
- **Kit kodunu uyarlamaya çalışmak: önerilmez (0 gün)** — C# WPF, derlenmeyen `WseLoader`, `si.cb` eksik `WarbandLoader` ve yanlış `rgl_config` anahtarları nedeniyle düzeltme maliyeti sıfırdan yazımdan fazladır.

## Riskler ve tuzaklar

- **Bakımsız ve kanıtsız:** 2018-01-26, 6 commit, 0 yıldız, README/test/CI yok; çalıştığına dair kanıt yok, bu raporda da çalıştırılmadı (C#/.NET ortamı koşulmadı).
- **Kod hataları:** `WarbandLoader` `STARTUPINFO.cb` atamıyor (`WarbandLoader.cs:118-121`); `WseLoader` `string`'i `IntPtr` parametreye geçiriyor (`WseLoader.cs:47-57`, `:137`) → derlenmez; her iki loader da `SetActiveMod("Native")` sabitliyor (`:103`, `:107`), yani seçili modu değil Native'i aktif eder; `MainWindow.xaml.cs:8` WSE'yi kapatıyor.
- **Kırılgan oyun başlatma:** `PushPlayButton` sabit pencere başlığı `"Mount&Blade Warband"` ve `1029` denetim kimliğine dayanır, oyun açılmazsa sonsuz döngüde bekler (`LoaderBase.cs:41-50`); WSE/WSE2 sürümlerine ve Steam dışı kurulumlara duyarlıdır.
- **`rgl_config` hataları:** Enable Sound Variation `cheat_mode`'a bağlı (`ConfigurationWindow.xaml.cs:73`), Load Textures on Demand `use_ondemand_textures_` yazıyor (`:82`); `SaveRglConfig` biçimi/yorumları bozuyor (`:27-36`); dosyada beklenen anahtar yoksa `KeyNotFoundException` (`:41`, `:55`); `%userprofile%\Documents` sabit yolu Türkçe/OneDrive Belgeler klasöründe yanlış.
- **Güncellik:** Yalnız 2018 WSE dönemi; WSE2 (veya Warband'ın kendi `-mod` parametresi) davranışının kaynağı değildir. 32-bit kayıt defteri görünümü (`WOW6432Node`) ve yönetici izinleri ele alınmamıştır.
- **Görsel/font lisansı belirsiz:** `Mordred` fontu ve PNG'lerin lisansı doğrulanamadı; kopyalanmamalıdır.

## Öneri

**Yalnız referans (P1); kod veya varlık kopyalama yok.** İlk somut adım: Studio "Oyna" paneli için Direct/WSE başlatma stratejisi ve `rgl_config.txt` ayar bölümü tasarım notunu çıkar; anahtar adlarını gerçek bir `rgl_config.txt` ve WSE2'nin güncel başlatma biçimiyle doğrula (gerekiyorsa `docs/CHECKUP.md` kuyruğuna tek adımlık oyun deneyi yaz) ve özelliği sıfırdan Rust/TypeScript ile uygula.
