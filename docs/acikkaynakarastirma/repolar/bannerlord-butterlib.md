# Bannerlord.ButterLib

> **Özet:** Bannerlord modları için MIT lisanslı ortak altyapı kütüphanesi: Harmony üstüne kurulu `DelayedSubModule` yaşam döngüsü aboneliği, `MBSubModuleBaseEx` gecikmeli olayları, DI/ayar alt sistemleri, Serilog günlüğü, dinamik API keşfi, save dönüştürücüleri ve çökme raporu/uploader. UW'ye kod olarak değil, yaşam döngüsü aşamaları, alt sistem ayar şeması ve hata paketi alanları için tasarım referansı olarak yarar; P1.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/BUTR/Bannerlord.ButterLib> |
| Son commit | 2026-09-18, `96a851b` (GitHub API `pushed_at`: `2026-09-18T18:44:13Z`; `git log -1`: `2026-09-18 21:43:03 +0300`; `git ls-remote HEAD` aynı SHA) |
| Lisans | MIT — GitHub API `license.spdx_id: MIT`; klon `LICENSE.txt:1-3` ("MIT License", Copyright 2020 BUTR Team); `src/Bannerlord.ButterLib/Bannerlord.ButterLib.csproj:27` `<PackageLicenseExpression>MIT</PackageLicenseExpression>` |
| Klon | `_yerel/acikkaynakarastirma/repolar/bannerlord-butterlib/` — SHA `96a851bb780812b2a689d6636837e5dddcbc80b4` (`git log -1`, dal `dev`) |
| Dil / boyut | C# / .NET (`net472`, `net6.0-windows`, `netstandard2.0` referans); 238 dosya, 123 C# (~9.223 satır); 3 test projesi + 9 `[Test]` birim testi + 3 oyun içi elle test modülü; DocFX belgeleri; `supported-game-versions.txt`: 42 oyun sürümü |
| Öncelik | P1 — v0.5 tasarım/format referansı: UW `uw_sim`/Studio yaşam döngüsü, alt sistem ayarları ve `uw log` hata paketi alanları. |

## Ne yapar (kanıtlı)

**Depo yapısı ve sürüm desteği:**

- GitHub API: `archived: false`, `stargazers_count: 29`, `default_branch: dev`, boyut ~7,33 MB. Son sürüm `changelog.txt:2` `2.12.0`; en yeni değişiklik satırı "Updated to v1.4.8 and v1.5.1". `supported-game-versions.txt:1-42` 42 oyun sürümü listeler (`v1.5.1` … `v1.0.0`).
- `build/common.props:3-22`: `Version 2.12.0`, `BaseGameVersion 1.0.0`, Harmony `2.2.2`, `BUTRSharedVersion 3.0.0.142`, CrashReport `14.0.0.99`; `SGVFile` ile desteklenen sürüm listesi MSBuild'e okutulur (`:65-80+`).
- İki proje: NuGet kütüphanesi `src/Bannerlord.ButterLib/` (`netstandard2.0` için yalnız referans derlemesi, `Bannerlord.ButterLib.csproj:119-130`) ve oyun modu `src/Bannerlord.ButterLib.Implementation/` (`AssemblyName $(MSBuildProjectName).$(GameVersion)`, `Bannerlord.ButterLib.Implementation.csproj:14`). README'nin işaret ettiği belgeler `docs/articles/` altında ayrı DocFX yapısındadır.

**1) DelayedSubModule — SubModule yaşam döngüsüne ön/son abonelik**

- `src/Bannerlord.ButterLib/DelayedSubModule/DelayedSubModuleManager.cs:18-24` desteklenen metotlar: `OnSubModuleLoad`, `OnSubModuleUnloaded`, `OnBeforeInitialModuleScreenSetAsRoot`, `OnGameStart`, `OnGameEnd`.
- Statik kurucu (`:45-63`) `MBSubModuleBase`'in bu beş metodunu Harmony postfix ile sarar; her çağrıda `SubscriptionGlobalEventArgs(instance.GetType(), isBase: true, AfterMethod, methodName)` yayınlar (`:64-88`). `Register(Type, priority, before, after)` (`:110-164`) hedef türün bildirilen metotlarına prefix ve postfix ekler; aynı `Key(Type, Priority, Before, After)` ikinci kez eklenmez (`:112-114`, `:281`).
- `Subscribe(...)` (`:221-279`): `GetLoadedModules()` içindeki çağıran ve hedef modül konumlarına bakar; hedef henüz çağrılmadıysa delegeyi `OnMethod` kuyruğuna ekler (`:248-257`); aynı konumdaysa `BeforeMethod` hemen, `AfterMethod` kuyrukla çalışır (`:258-274`); hedef zaten çağrıldıysa delege anında bir kez çağrılır (`:275-278`). Olay bağımsız değişkeni `IsBase` (temel sanal mı, türetilmiş override mı), `SubscriptionType` (`BeforeMethod`/`AfterMethod`, `SubscriptionType.cs:3-7`) ve metod adını taşır (`SubscriptionEventArgs.cs:17-41`, `SubscriptionGlobalEventArgs.cs:17-75`).
- Belgelenen tuzaklar (`docs/articles/DelayedSubModule/Overview.md:46-49`): override `base.Method()` çağırırsa iki kez tetiklenir, `IsBase` ile süzülmeli; hedef zaten yüklendiyse delege hemen çalışır; yalnız aynı yaşam döngüsü metodunun içinden abone olunabilir (ör. `OnBeforeInitialModuleScreenSetAsRoot` aboneliği `OnSubModuleLoad` içinden yapılamaz).

**2) MBSubModuleBaseEx — tüm modüller bittikten sonra gecikmeli olaylar**

- `src/Bannerlord.ButterLib/MBSubModuleBaseExtended/MBSubModuleBaseEx.cs:9-26` ve `IMBSubModuleBaseEx.cs:8-25`: `OnAllSubModulesUnLoaded`, `OnBeforeInitialModuleScreenSetAsRootDelayed`, `OnGameStartDelayed`, `OnGameEndDelayed` sanal olayları.
- Uygulama Harmony + IL transpiler: `Implementation/MBSubModuleBaseExtended/MBSubModuleBaseExSubSystem.cs:33-60` `ModulePatch.Enable/Disable`; `Implementation/MBSubModuleBaseExtended/Patches/ModulePatch.cs:28-31` oyun 1.3.15'te yeniden adlandırılan metodu (`FinalizeSubModulesBases` yoksa `FinalizeSubModules`) arar; `:61-102` `SetInitialModuleScreenAsRootScreen` gövdesinde `Endfinally`'den sonra gecikmeli çağrıyı enjekte eder; `:113-128` kaldırma sonrası `IMBSubModuleBaseEx` modüllerinin `OnAllSubModulesUnLoaded` çağrısını yapar.
- Açık itiraf (`MBSubModuleBaseExSubSystem.cs:48-50`): "`Module.InitializeSubModules`'ı yamalayacak bir yol yok; son yüklenen submodule'ü yamamak denendi, `PatchAll()` çağrısıyla sorun çıkardı; bu yüzden `OnAllSubModulesLoaded` olayı tamamen kaldırıldı." Bu, dışarıdan kancalamaya dayalı yaşam döngüsü eklentilerinin kırılganlığının somut kanıtıdır.

**3) DI, alt sistemler, ayarlar ve günlük**

- `ButterLibSubModule.cs:55-83`: `OnServiceRegistration` içinde `ServiceCollection` kurulur; `BeforeInitialization` eylemleri, Serilog günlük sağlayıcıları (`butterlib.txt`, `trace.txt`, `:72-74`) ve alt sistemler eklenir (`DelayedSubModuleSubSystem`, `ExceptionHandlerSubSystem`, `CrashUploaderSubSystem`, `SubModuleWrappers2SubSystem`). `:86-119` `OnSubModuleLoad` servis sağlayıcıyı alır, gecikmeli servis oluşturmayı yönetir, alt sistemleri etkinleştirir. `Implementation/SubModule.cs:32-79` uygulama alt sistemlerini (`DistanceMatrix`, `HotKeys`, `MBSubModuleBaseEx`, `ObjectSystem`, `SaveSystem`) kaydeder; `Debug.DebugManager`'ı `DebugManagerWrapper` ile sarar (`:70-71`).
- Alt sistem sözleşmesi `src/Bannerlord.ButterLib/SubSystems/ISubSystem.cs` (klon ağacında var; `DelayedSubModuleSubSystem.cs:5-22` örneğinden alanlar: `Id`, `Name`, `Description`, `IsEnabled`, `CanBeDisabled`, `CanBeSwitchedAtRuntime`, `Enable`, `Disable`). Ayarlar `SubSystems/Settings/SubSystemSettingsProperty{Bool,Int,Float,Text,Dropdown}.cs` ve `SubSystemSettingsDeclaration.cs` ile tanımlanır; `SettingsProvider.PopulateSubSystemSettings` (`MBSubModuleBaseExSubSystem.cs:38`) ayarı okur.
- Özellik listesi README `README.md:47-62`: DelayedSubModule, DistanceMatrix, HotKeys, `MBSubModuleBase` genişletmesi, SaveSystem, SubModuleWrappers, DependencyInjection, Serilog tabanlı Logging; eski özellikler AssemblyVerifier ve CampaignIdentifier. Kaynak karşılıkları: `HotKeys/`, `DistanceMatrix/`, `ObjectSystem/`, `Options/`, `Logger/`, `SaveSystem/`, `SubModuleWrappers2/`.

**4) DynamicAPI — isteğe bağlı modlar arası API keşfi**

- `src/Bannerlord.ButterLib/DynamicAPI/DynamicAPIClassAttribute.cs:8-16` (`[DynamicAPIClass("ad")]`) ve `DynamicAPIMethodAttribute.cs:5-14` (`[DynamicAPIMethod("ad")]`).
- `DynamicAPIProvider.cs:16-19`: istekler `OnBeforeInitialModuleScreenSetAsRoot` aşamasında hazır olur, çünkü tüm SubModule'lerin `OnSubModuleLoad`'unu beklemek gerekir. `:82-119` yalnız yüklü modüllere ait assembly'leri tarar; sınıf ve metotları öznitelik adına göre sözlüğe koyar; statik/örnek ayrımı anahtarda `0static_`/`0instance_` önekiyle kodlanır (`:76-80`); `CachedActivators` (`:38`) etkinleştiricileri önbelleğe alır. Bu, sert derleme bağımlılığı olmadan "bu modül şu API'yi sunuyor mu?" sorusunun çalışma anındaki çözümüdür.

**5) SaveSystem, ExceptionHandler, CrashUploader**

- `src/Bannerlord.ButterLib/SaveSystem/DictionaryToArrayConverter.cs:10-72`: Newtonsoft.Json dönüştürücüsü; sözlükleri dizi olarak yazıp (anahtar/değer çiftleri) okumada hem dizi hem nesne biçimini kabul eder (taşınabilir save/ayar biçimi). `TaleWorldsContractResolver*.cs`, `MBObjectBaseConverter.cs`, `MBGUIDConverter.cs` oyun tipleri için özel çözümleyiciler.
- `ExceptionHandler/ExceptionReporter.cs:28-75`: `[BLSEExceptionHandler]`; `BUTR.CrashReport` ile rapor modeli üretir (`CrashReportInfo.Create`, `HarmonyProvider`, `StacktraceFilter`), `CrashReportImGui.ShowAndWait` ardından WinForms yedeği. `CrashUploader/BUTRCrashUploader.cs:21-64`: raporu gzip'li JSON olarak `BUTRUploadUrl` assembly metadata'sındaki adrese POST eder; ağ hatası sonuç nesnesiyle döner.
- `ImplementationLoaderSubModule.cs:29-117`: `Bannerlord.ButterLib.Implementation.*.dll` dosyalarını bulur, her birinin assembly metadata'sından oyun sürümünü okur, eşleşen uygulamayı (yoksa en yeni olanı) `Assembly.LoadFrom` ile yükler; `Bannerlord.ButterLib.csproj:95-100` desteklenen her oyun sürümü için `InternalsVisibleTo` üretir. Yani 42 oyun sürümü tek modül olarak, sürüme özel uygulama assembly'leriyle dağıtılır.

**Test ve CI gerçekliği:**

- `tests/` altında 3 test projesi var: `Bannerlord.ButterLib.Tests` (DelayedSubModule, SaveSystem/JsonSerialization, AlphanumComparator, ApplicationVersionUtils), `Bannerlord.ButterLib.Implementation.Tests` (DependencyInjection), `Bannerlord.ButterLib.ObjectSystem.Test` + `HotKeys.Test` (oyun içi elle modüller). Toplam 9 `[Test]` metodu (NUnit, `Assert.*`).
- `.github/workflows/test.yml:33-65`: testler `windows-latest` üzerinde **Steam'den oyun dosyalarını indiren** `butr/actions-tests-setup` ile koşar (`STEAM_LOGIN`/`STEAM_PASSWORD` ve depot `261551 261552`); oyun klasörü verilmezse csproj referans assembly'lere düşer (`tests/Bannerlord.ButterLib.Tests/Bannerlord.ButterLib.Tests.csproj:42-47`). `.github/workflows/test-full.yml:40-75`: 42 desteklenen oyun sürümünün tamamı için `DepotDownloader` ile ayrı ayrı indirip test eder. Yani testler oyun ikililerine/Steam hesabına bağımlıdır; bu repoda saf, kendi başına koşan bir test paketi değildir.
- CI ayrıca OpenCover + ReportGenerator + Codecov kapsama yükler (`.github/workflows/test.yml:71-103`).

## Lisans ve kod alınabilir mi

MIT (`LICENSE.txt:1-3`; API `spdx_id: MIT`; NuGet `PackageLicenseExpression=MIT`, `Bannerlord.ButterLib.csproj:27`). UW'nin PolyForm-Noncommercial-1.0.0 kuralına göre **kod atıfla alınabilir**; atıf ve MIT lisans bildirimi taşınmalıdır. Bununla birlikte:

- Buradaki kod C#/.NET, Harmony, TaleWorlds ve NuGet paketlerine (Serilog, Microsoft.Extensions.*, Newtonsoft.Json, BUTR.CrashReport, Bannerlord.BUTR.Shared) bağlıdır; Rust/UW tarafına doğrudan kopyalanabilir küçük, bağımsız bir parça yoktur. Pratik yol kodu portlamak değil, davranış/alan şemasını referans alıp gerekirse Rust'ta kendi küçük yapıtını yazmaktır.
- Depodaki `Bannerlord.ReferenceAssemblies.*` gibi NuGet bağımlılıkları ve oyun dosyaları bu klonun içinde değildir; onların lisansı bu MIT kapsamına girmez.
- Crash uploader'ın ağ davranışı ve kullanıcı verisini dışarı göndermesi UW'ye kopyalanmamalıdır (fikir düzeyinde bile varsayılan kapalı, açık rızalı olmalıdır).

## UW'ye somut kazanç

1. **`uw_sim` / Studio Watch yaşam döngüsü aşama modeli.** `DelayedSubModuleManager.cs:18-24,248-278` ve `MBSubModuleBaseEx.cs:14-26` birlikte net bir aşama sözleşmesi verir: beş temel an (`OnSubModuleLoad`, `OnSubModuleUnloaded`, `OnBeforeInitialModuleScreenSetAsRoot`, `OnGameStart`, `OnGameEnd`) + "tüm modüller bu aşamayı bitirdikten sonra" gecikmeli olaylar (`OnBeforeInitialModuleScreenSetAsRootDelayed`, `OnGameStartDelayed`, `OnGameEndDelayed`, `OnAllSubModulesUnLoaded`). Ayrıca abonelik sırası kuralları: hedef henüz çalışmadıysa kuyruğa al, çalıştıysa hemen çağır, `before/after` ve öncelik parametreleri, temel sanal/override ayrımı (`IsBase`). UW `uw_sim` olay döngüsü ve Studio Watch panelinde "hangi modül/özellik hangi aşamada, hangi sırayla, hangi kancalar önce/sonra" görünümü tasarlanırken bu alanlar birebir kontrol listesi olarak kullanılabilir; özellikle "gecikmeli aşama" ayrımı, bir özelliğin diğer modların yüklemesini beklemeden güvenle başlamasını açıklar. UW'nin statik derleyici/oyun içi betik yapısı Harmony çalışma anı yamalarından farklıdır; amaç aynı kavramları UW'nin kendi olay kancalarına taşımaktır.
2. **Studio ayar/alt sistem şeması.** `ISubSystem` alanları (Id, Name, Description, IsEnabled, CanBeDisabled, CanBeSwitchedAtRuntime) ve `SubSystemSettingsPropertyBool/Int/Float/Text/Dropdown` dosyaları, bir ayar ekranını "alt sistem listesi + her alt sistemin açılabilir/kalıcı olarak kapatılabilir/çalışma anında değiştirilebilir olması + tipli alanlar" olarak modellemek için hazır bir alan listesidir. UW Studio'nun ayarlar/panelleri veya `uw_sim` ayar dosyası için "her panel/özellik kapatılabilir mi, yeniden başlatma ister mi, ayarları hangi tiplerde?" sorularının şeması buna benzetilebilir. `SubSystemSettingsDeclaration` / `SettingsProvider` ikilisi de ayarların varsayılan + kullanıcı değeri + doğrulama olarak ayrılmasına örnektir.
3. **`uw log` / Studio teşhis ve hata paketi alanları.** `ExceptionReporter.cs:51-62` ve `BUTRCrashUploader.cs:21-41`: istisna + Harmony yama listesi (`HarmonyProvider`) + yüklü modüller + sürüm metadata'sı + log kaynakları tek modelde toplanıp ImGui/WinForms/HTML/ZIP olarak gösterilir. UW'nin `uw log` ve hata paketinde bulunması gereken alanlar için referans: derleyici sürümü/build-id, etkin özellik/paket listesi, kanca/patch zinciri (`Harmony` karşılığı UW olay bağlantıları), kaynak satırı eşlemesi, ham log ekleri. `StacktraceFilter` ve kalıcı rapor dosyası davranışı (`V3CompatReport` benzeri) da örnek.
4. **Dinamik/isteğe bağlı API keşfi (`DynamicAPIProvider.cs:82-137`).** UW paketleri arasında "şu paket varsa şu API'yi kullan, yoksa özelliği atla" senaryosunda, API'yi sunanın öznitelikle ilan etmesi ve tüketicinin yalnız yüklü modül assembly'lerinde araması fikir olarak kullanılabilir; UW Pack/Merger manifestindeki `optional` bağımlılığın çalışma anı karşılığı olarak ayrıştırma raporunda "kim kimi sağlıyor" bilgisi bu yaklaşımla modellenebilir. UW'de kod yansıma yerine derleme zamanı sembol/atlas çözümüyle yapılacağı için bu bir *kavramsal* referanstır.
5. **Çok sürümlü uygulama dağıtımı (`ImplementationLoaderSubModule.cs:57-117`, 42 sürüm listesi).** Tek modül içinde sürüme özel uygulama assembly'leri ve sürüm seçimi; UW'nin farklı Warband/Native veya WSE2 profilleri için paket sürüm matrisi tasarımına (hangi profil hangi dosya, uyumluluk tablosu, test matrisi) örnek. Dikkat: ButterLib eşleşme yoksa en yeniyi yükler; UW'de bu davranış yerine açık hata/uyarı tercih edilmelidir.

## Maliyet (gün)

**Yaklaşık 2 gün (referans çıkarımı ve tasarım notu; C# kodu portlanmaz).** Dağılım: ~0,5 gün `DelayedSubModuleManager` + `MBSubModuleBaseEx` + `ModulePatch` incelemesi ve yaşam döngüsü aşama/abonelik tablosunun çıkarılması; ~0,5 gün `ISubSystem`/ayar özellik tipleri + `DynamicAPIProvider` alanlarının UW Studio/`uw_sim` tasarım terimlerine eşlenmesi; ~0,5 gün `ExceptionReporter`/`BUTRCrashUploader` hata paketi alanlarının `uw log` ile karşılaştırılması; ~0,5 gün belirsizlik payı ve gözden geçirme. Bu repo yalnız tasarım referansı olduğundan çalışan bir UW eşdeğeri yazmak ayrı ROADMAP işidir (yaşam döngüsü/ayar altyapısına göre 3–6 gün+); bu raporun maliyeti ona dahil değildir.

## Riskler ve tuzaklar

- **Dış kancalara kırılgan bağımlılık:** `MBSubModuleBaseExSubSystem.cs:48-50` oyunun `Module.InitializeSubModules` metodunu yamalamanın mümkün olmadığını, denenen yolun modların `PatchAll()`'ını bozduğunu ve olayın kaldırıldığını söylüyor; `ModulePatch.cs:28-31` oyun 1.3.15'te metot adının değiştiğini gösteriyor. Bu, UW'de dışarıdan IL/Harmony yamalayan bir çalışma anı tasarlanmamalı; UW kancaları kendi derleyici/çalışma zamanı sözleşmesinde tanımlanmalı dersidir.
- **Harmony 2 vs 3 geçişi:** `build/common.props:9-10` Harmony `2.2.2` ve `HarmonyExtensions 3.2.0.77`; `Bannerlord.ButterLib.Implementation.csproj:38` "v2.3.3 veya üstüne yükseltilene kadar Bannerlord.Lib.Harmony kullan" yorumu var (Bannerlord.Harmony deposu artık `2.4.3.0` pinliyor). Bu tür çapraz repo sürüm kaymaları UW'nin kit sürüm sabitlemesi için uyarıdır.
- **Testler dış ortama bağımlı:** Testler Steam'den oyun dosyası indirmeye ve gizli Steam kimlik bilgilerine dayanır (`test.yml:43-51`); 42 sürüm testi ağır bir matristir. UW bunları doğrudan çalıştıramaz; yalnız davranış/alan referansı alınmalı.
- **Gizlilik ve ağ:** `BUTRCrashUploader.cs:31-43` raporu uzak adrese POST eder (URL assembly metadata'sından gelir). UW'de otomatik yükleme varsayılanı olmamalı; kopyalanacak bir tasarım değildir.
- **Kapsam şişmesi:** Serilog + Microsoft.Extensions.DependencyInjection + Newtonsoft.Json + BUTR.CrashReport + oyun referansları büyük bir bağımlılık yüzeyidir. UW bu kütüphaneleri eklemek zorunda değildir; yalnız kavramları (aşama, alt sistem, ayar tipi, hata paketi alanı) almalıdır.
- **Lisans:** MIT kod alımına izin verir, ancak dosya başında atıf/lisans bildirimi zorunludur; NuGet'ten gelen oyun referans assembly'leri ve BUTR.CrashReport gibi bağımlılıklar bu MIT kapsamında değildir.

## Öneri

**Yalnız referans / kalıp (P1); kod portu önerilmez.** İlk somut adım: `DelayedSubModuleManager.cs:18-24,110-164,221-279`, `MBSubModuleBaseEx.cs:9-26`, `ISubSystem` ve `SubSystems/Settings/*` dosyalarından üç tabloluk kısa bir "UW yaşam döngüsü + alt sistem ayar alanları + hata paketi alanları" tasarım notu çıkarılıp `uw_sim`/Studio Watch ve `uw log` için kabul ölçütlerine (hangi aşamalar, hangi abonelik sırası, hangi ayar tipleri, raporda hangi alanlar) dönüştürülmesi; bu not ayrı bir ROADMAP maddesi açılmadan önce sahibinin onayına sunulmalıdır.
