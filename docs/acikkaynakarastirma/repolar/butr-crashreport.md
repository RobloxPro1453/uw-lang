# BUTR.CrashReport

> **Özet:** .NET oyunları için Harmony yamalarını, yüklü mod/eklentileri ve derlenmiş (IL/C#/native) yığın çerçevelerini tek bir sürümlü JSON modeline toplayıp HTML/ZIP raporuna çeviren MIT lisanslı kütüphane. UW'de `uw report`/`uw log` metin ve kaynak eşlemesi zaten var; eksik olan **tek tıkla, sürümlü, kişisel yolu maskelenmiş makine-okunur hata paketi** (JSON + log + kaynak dilimi + kilit özeti) için model, anonimleştirme ve ZIP/HTML iş akışı referansıdır. P1 — uyarla/referans; C#/.NET kodu taşınmaz, şema ve akış Rust'ta yazılır.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/BUTR/BUTR.CrashReport> |
| Son commit | 2026-12-09, `bce0353` (GitHub API `pushed_at=2026-12-09T08:35:47Z`, `stars=2`, `archived=false`; klon `git log -1`: `2026-12-09 10:35:46 +0200`; erişim 2026-12-18) |
| Lisans | MIT — GitHub API `license.spdx_id=MIT`; klondaki `LICENSE` (Copyright 2023 Bannerlord's Unofficial Tools & Resources) tam MIT metni |
| Klon | `_yerel/acikkaynakarastirma/repolar/butr-crashreport/` — SHA `bce03537c1bacd875f428c32161fea5303219f09` (`git log -1`; `git clone --depth 1`) |
| Dil / boyut | C# (.NET; `netstandard2.0`, `net45`, `net6.0`–`net8.0` hedefleri karışık); `src/` altında 12 proje, 141 `.cs` ≈ 11.218 satır; API `size=22.526 KB`; test projesi/yok |
| Öncelik | **P1** — v1/v0.4.0 kritik yolu değil; `uw report --json` + `uw log` üzerine hata paketi ve Studio dışa aktarması için doğrudan şema/akış referansı |

## Ne yapar (kanıtlı)

- **Toplama ve tek model:** `CrashReportInfo.Create` istisnayı, yüklü modülleri, yükleyici eklentilerini, derlemeleri ve Harmony yamalarını toplar (`src/BUTR.CrashReport/CrashReportInfo.cs:145-175`); `ToModel` bunları `CrashReportModel`'e çevirir (`CrashReportInfo.cs:23-68`). Model sürümlüdür: `Version = 14` (`CrashReportInfo.cs:85`); README yalnız JSON modelini etkileyen değişikliklerin sürümü artırdığını söyler (`README.md:97-98`).
- **Model alanları:** `Id`, `Version`, `Exception`, `Metadata`, `Modules`, `InvolvedModules`, `EnhancedStacktrace`, `Assemblies`, `NativeModules`, `HarmonyPatches`, `LoaderPlugins`, `InvolvedLoaderPlugins`, `AdditionalMetadata` (`src/BUTR.CrashReport.Models/CrashReportModel.cs:10-85`).
- **Zenginleştirilmiş yığın izi:** Her çerçeve için yürüyen metot, özgün metot, yama metotları, IL/native ofset, "çerçeveden metot çözülemedi" işareti ve Native/IL/IL+C#/C# talimatları saklanır (`src/BUTR.CrashReport/Utils/CrashReportModelUtils.cs:47-139`). Oyun çekirdeği/modülü veya "derlemeye kapalı" derlemeler için C#/IL+C# derlemesi atlanır (`CrashReportModelUtils.cs:89-96`).
- **Harmony farkındalığı:** Başlangıçta `GetAllPatchedMethods`/`GetPatchInfo` ile tüm yamalı metotlar toplanır (`CrashReportInfo.cs:170-175`); yama metotları modül/eklenti kimliğiyle eşlenir ve yama türü ek metadata olarak eklenir (`CrashReportModelUtils.cs:54-80`, `:304+`).
- **Entegrasyon arayüzleri:** `IAssemblyUtilities`, `ICrashReportMetadataProvider`, `IHarmonyProvider`, `ILoaderPluginProvider`, `IModuleProvider`, `IModelConverter`, `IPathAnonymizer`, `IStacktraceFilter` (`README.md:58-70`, `src/BUTR.CrashReport/Interfaces/`). Bannerlord, BepInEx 5/6 ve eski Bannerlord HTML raporları için ayrı uyarlamalar; derleyiciler ILSpy/Iced/AsmResolver paketleriyle (`src/*/*.csproj`).
- **Dışa aktarma biçimleri:** ZIP oluşturucu `crashreport.json`, `logs.json`, `minidump.dmp`, `save.sav`, `screenshot.bmp` girdilerini sırayla yazar (`src/BUTR.CrashReport.Renderer.Zip/CrashReportZip.cs:8-53`). HTML oluşturucu istisna, zenginleştirilmiş yığın izi, ilgili modüller/eklentiler, kurulu modüller, yüklü eklentiler, derlemeler, native modüller, Harmony yamaları ve log dosyaları bölümlerini üretir (`src/BUTR.CrashReport.Renderer.Html/CrashReportHtml.cs:87-624`); `AddData` minidump/kayıt/ekran görüntüsü/JSON modelini sayfaya gömer (`CrashReportHtml.cs:14-23`).
- **Dönüştürücü araç:** `BUTR.CrashReport.Tool` bir ZIP'i veya URL'yi açar; `crashreport.json` + `logs.json` okur, minidump/kaydı gzip+base64, ekran görüntüsünü base64 yapıp tek HTML yazar (`src/BUTR.CrashReport.Tool/Program.cs:34-72`).
- **Gizlilik/anonymleştirme:** `Anonymizer`, `%SystemRoot%`, `%ProgramFiles%`, `%AppData%`, `%LocalAppData%`, `%UserProfile%`, Steam uyumluluk değişkenleri gibi ortam yollarını ve `steamapps`, `XboxGames`, `GOG Games`, `Epic Games`, `.local` parçalarını sabit adlarla değiştirir (`src/BUTR.CrashReport/Utils/Anonymizer.cs:25-110`).
- **Depo yapısı:** 12 C# projesi, 141 `.cs`; `tests/` veya test projesi yok, `[Fact]`/`[Theory]`/`Test(` taraması 0 döndü (klon 2026-12-18). `.github/workflows/` yalnız `publish.yml` ve `publish-wasm-deploy.yml`; klonda derleme/test çalıştırılmadı.

## Lisans ve kod alınabilir mi

- **Alınabilir (MIT).** GitHub API `MIT`, `LICENSE` dosyası tam MIT metni. Dosyaların başına telif/lisans bildirimi korunarak kod alınabilir; NuGet bağımlılıkları (ICSharpCode.Decompiler, Iced, AsmResolver, Newtonsoft.Json, ImGui.NET, Silk.NET vb.) kendi lisanslarına tabidir.
- Ancak pratikte C#/.NET kodu UW Rust çalışma alanına doğrudan taşınamaz; değerli olan **model alanları, sürümleme, anonymleştirme tablosu ve ZIP/HTML sözleşmesidir**. Bu fikirler telif kapsamı dışında kalır; kod alıntılanırsa yalnız MIT bildirimiyle ve ayrı iş maddesinde yapılmalıdır.

## UW'ye somut kazanç

- UW'de bugün `uw why`, `uw report`, `uw llm` ve `uw log` komutları bağlıdır (`crates/uw_cli/src/main.rs:270-297`). `uw report` deterministik metin/JSON özet üretir; kişisel mutlak yolları temizler; `--json` aynı olguları tek nesne olarak verir (`crates/uw_cli/src/report.rs:1-32`). `crates/uw_cli/src/report.rs` başlığı `uw report --log` (hata + kaynak dilimi + son `rgl_log` satırları) bloğunu ertelenen doğal sonraki adım olarak anar (`report.rs:34-36`). `uw log` ise Warband `rgl_log.txt` betik hatalarını `.uw` satırına bağlar (`crates/uw_cli/src/log.rs:1-10`).
- **Kapanan eksik:** Tek dosyada/dosyada toplanmış "hata paketi" (sürümlü JSON + kaynak dilimi + son loglar + proje kilit özeti + derleyici/kit sürümü + isteğe bağlı ekran görüntüsü/kayıt) ve bunu Studio'dan tek tıkla dışa aktarma yok. BUTR.CrashReport'un modeli bunun için somut iskelet verir: `Id`+`Version`+`Metadata`+`AdditionalMetadata`, ilgili modül/eklenti bağlantıları, girdi listesi ve JSON'ı tek ZIP'te toplama (`CrashReportModel.cs`, `CrashReportZip.cs`).
- **Studio yerleşimi:** `Sorunlar` / `Konsol` panosundan "Hata paketi oluştur" (JSON + son `rgl_log` + kaynak dilimi + lock hash'leri + isteğe bağlı minidump/save/screenshot); `Paketleme` panosu bunu sürüm eki gibi taşıyabilir. Aynı model `uw report --json`'a `bug_bundle` alanı olarak eklenebilir.
- **Aktarılabilir güvenlik fikri:** Ortam değişkeni tabanlı yol tokenizasyonu (`%UserProfile%`, `%AppData%`, Steam compat) ve "korumalı derlemeyi derleme dışı bırak" bayrağı (`CrashReportModelUtils.cs:89-96`) → UW'de TaleWorlds kit metnini paket dışında tutma ve şüpheli mutlak yolları `USERPROFILE`/`APPDATA`/`STEAMAPPS` gibi sabitlerle maskeleme olarak uyarlanabilir. UW'de `report_no_personal_paths` testi zaten var (`report.rs:1832` civarı); bu tablo genişletilmiş test senaryosu olur.

## Maliyet (gün)

- **Salt referans okuma + şema çıkarımı: 0,5–1 gün** — model alanları, sürümleme ve anonymleştirme tablosunu UW ihtiyacına göre sadeleştirmek.
- **Rust ile `uw_cli` hata paketi + anonimleştirme + ZIP + testler: 3–5 gün** — `report`/`log` verisini sürümlü JSON'a yazmak, token maskeleme, ZIP manifesti (`report.json`, `logs.json`, `source.json` vb.), deterministik çıktı ve kişisel-yol testleri; kaynak dilimi `rgl_log`/`.uwmap`ten zaten mevcut verilerle üretilir.
- **Studio paneli + HTML görüntüleyici + isteğe bağlı ek dosyalar: 3–5 gün** — "tek tıkla hata paketi", önizleme, açık rıza gerektiren ek dosya seçimi, dışa aktarma; toplam **6–10 gün**. Gerekçe: C# portu değil, sınırlı sayıda veri modeli + IO + UI işi; `uw report --json` zaten altyapıyı sağlıyor.

## Riskler ve tuzaklar

- **Platform/bağımlılık uyumsuzluğu:** Depo .NET/Bannerlord/Harmony/MonoMod/ILSpy ekosistemine gömülü; 12 projenin çoğu UW için anlamsız. C# kodunu port etmeye kalkmak büyük ve gereksiz maliyet.
- **Test yokluğu:** Klonda test projesi/test yok; davranış kanıtı yalnız kod okumasıdır, çalıştırılarak doğrulanmadı. Model alanlarını kopyalarken uydurma değil UW ihtiyacına göre tanımlamak gerekir.
- **Mahremiyet yanılsaması:** Anonymizer yalnız dosya yollarını değiştirir; ZIP'in "fat" hâli `save.sav`, `minidump.dmp`, ekran görüntüsü ve tüm logları içerir (`CrashReportZip.cs:14-50`). UW hata paketi varsayılan olarak minimal olmalı; kayıt/ekran görüntüsü/kit dosyaları açık rıza ve ayrı testle eklenmeli, TaleWorlds dosyaları asla girmemeli.
- **Lisans bildirimi:** MIT kod alıntılanırsa telif/lisans metni korunmalı; NuGet bağımlılık lisansları ayrıdır. Doğrudan kopya yerine şema+fikir tercih edilmeli.
- **Bakım hızı:** Son commit 2026-12-09, 2★, 0 fork (API); küçük bir topluluk projesi. Uzun vadeli bağımlılık değil, tek seferlik referans.

## Öneri

**P1 — uyarla / referans (kod kopyalama yok).** İlk somut adım: `crates/uw_cli/src/report.rs` + `log.rs` verisini kullanan sürümlü bir `BugReportModel` (JSON şeması v1: proje türü, derleyici/kit sürümü, `uw.lock`/`native.lock`/`slots.lock` varlık+hash özeti, `check` özeti, son `rgl_log` hataları + eşlenen `.uw` satırı, kaynak dilimi) eklemek ve `uw report --json`/`--out` ile yazdırmak; aynı işte `%UserProfile%`/`%AppData%`/`steamapps` token maskeleme testini yazmak. Studio tarafında "Sorunlar" panosuna "Hata paketi (ZIP)" düğmesi ikinci adım olur; minidump/save/screenshot yalnız açık onayla ve ayrı testle eklenir.
