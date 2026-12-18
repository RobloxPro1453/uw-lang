# BepInEx

> **Özet:** Unity/XNA/.NET oyunları için olgun bir plugin yükleyici ve preloader patching framework'ü; eklenti keşfi (Cecil metadata + önbellek), GUID/semver bağımlılık grafiği, yetersiz bağımlılıkları toplu hata listesine yazma, TOML benzeri ayar dosyasında bilinmeyen anahtarları koruma ve çekirdek/preloader ayrımı UW Pack ve açılış yaşam döngüsü için değerli bir mimari referanstır. **LGPL-2.1-only** olduğundan kodu alınamaz; yalnız fikir, iş akışı ve tasarım okunur (P1).

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/BepInEx/BepInEx> |
| Son commit | 2026-12-18, kısa `54792c7` (`git log -1`: `2026-12-18 02:15:37 +0100`; GitHub API `pushed_at=2026-12-18T01:15:42Z`, `archived=false`; erişim 2026-12-18) |
| Lisans | **LGPL-2.1-only** — GitHub API `license.spdx_id="LGPL-2.1"`; `LICENSE` GNU Lesser General Public License Version 2.1; `Directory.Build.props` `<PackageLicenseExpression>LGPL-2.1-only</PackageLicenseExpression>`; `README.md` "licensed under the LGPL-2.1" |
| Klon | `_yerel/acikkaynakarastirma/repolar/bepinex/` — SHA `54792c7c5050542a8ae33ff1b4039c49a1fcf99f` (`git log -1`, tam klon `--depth 1`) |
| Dil / boyut | C# / .NET (`VersionPrefix 6.0.0`, `net35;netstandard2.0` çekirdek); klonda 155 dosya, 121 `.cs`, **15.140 satır C#**, 9 çalıştırılabilir `.csproj` + `build/Build.csproj`; test projesi bulunamadı |
| Öncelik | **P1** — v0.5 paket/manifest ve bağımlılık çözümleme tasarımına doğrudan örnek; LGPL nedeniyle yalnız referans |

## Ne yapar (kanıtlı)

- **Eklenti keşfi, assembly yüklemeden:** `BepInEx.Core/Bootstrap/TypeLoader.cs:27-56` `ICacheable`/`CachedAssembly<T>` (hash + seri hale getirilmiş metadata) tanımlar; `:67-73` `EnableAssemblyCache` ayarıyla Cecil tabanlı keşif önbelleğini yönetir. `BaseChainloader.ModifyLoadOrder` aynı GUID'li eklentileri gruplayıp en yüksek sürümü seçer, süreç filtresine uymayanları atlar (`BepInEx.Core/Bootstrap/BaseChainloader.cs:226-263`); `BepInPlugin` içermeyen assembly'ler `:96` dolaylarında keşiften elenir.
- **Manifest nitelikleri:** `BepInEx.Core/Contract/Attributes.cs:18-77` `BepInPlugin(GUID, Name, Version)` + semver ayrıştırma; `:82-100` `BepInDependency` ile `HardDependency`/`SoftDependency`; `:116-138` semver aralığı (`>=1.2.0`, `^1.2.0`, `~1.2.0`; düz sürüm tam eşleşme); `:184-218` `BepInIncompatibility`; `:224-229` `BepInProcess` süreç filtresi.
- **Bağımlılık çözümleme ve yükleme sırası:** `BaseChainloader.cs:219-306` GUID tekilleştirme → uyumsuzlukları çıkarma (`:266-291`) → `Utility.TopologicalSort` (`:299-305`). `BepInEx.Core/Utility.cs:122-171` DFS tabanlı topolojik sıralama; döngüde `Cyclic Dependency:` + yığın izini içeren istisna fırlatır. Yükleme döngüsü (`BaseChainloader.cs:351-455`) her eklenti için eksik zorunlu bağımlılık, aralığa uymayan sürüm ve "bağımlısı geçersiz" durumunu ayrı ayrı biriktirir; hataları `DependencyErrors` listesine ve `Logger`'a yazar, geçersiz eklentiyi kaydedip atlar, yükleme istisnasını yakalayıp geri alır.
- **Ayarlar (`ConfigFile`):** `BepInEx.Core/Configuration/ConfigFile.cs:265-305` bölüm/anahtar/değer satırlarını okuyup tanınmayanları `OrphanedEntries`'da saklar; `:310-355` kaydederken `Entries` + `OrphanedEntries` birleştirilir (bilinmeyen anahtarlar silinmez). `SaveOnConfigSet` / `TrySave` ile değişince otomatik kayıt, `ConfigReloaded`/`SettingChanged` olayları ve kilitleme vardır (`ConfigFile.cs:36-74, 452-476, 585-603`). `ConfigEntryBase.cs:12-55` tür dönüşümü ve değişiklik olayını; `AcceptableValueRange.cs` / `AcceptableValueList.cs` değer doğrulamasını; `TomlTypeConverter.cs:13+` metin↔değer dönüşümlerini taşır.
- **Preloader/patch ayrımı:** `BepInEx.Preloader.Core/Patching/BasePatcher.cs:9-50` patcher eklentisine `Info`, `Log`, `Config`, `Context` ve `Initialize()`/`Finalizer()` kancaları verir. `PatcherContext.cs:60-103` hedef assembly'leri, yüklenenleri, patcher listesini ve `PatchDefinition`'ları taşır. `AssemblyPatcher.cs:131-180` dizinden patcher'ları yükler, `[TargetAssembly]`/`[TargetType]` niteliklerini okuyup patch tanımlarına çevirir; `:140` "TODO: Add dependency ordering and process attribute filtering" diyerek burada bağımlılık sırasının henüz olmadığını açıkça belirtir.
- **Çalışma zamanı katmanları:** `BepInEx.Core` + `BepInEx.Preloader.Core` ortak çekirdek; `Runtimes/Unity/BepInEx.Unity.Mono`, `BepInEx.Unity.Mono.Preloader`, `BepInEx.Unity.IL2CPP` (Dobby/Funchook native detour sarmalayıcıları) ve `Runtimes/NET` (Framework/CoreCLR) ayrı hedefler. `HarmonyBackendFix.cs` `MONOMOD_DMD_TYPE` ile dynamicmethod/methodbuilder/cecil seçimini ayarlardan ortam değişkenine aktarır.
- **Günlükleme:** `Logger.cs:12-34` kaynak (`ILogSource`) ve dinleyici koleksiyonu; `DiskLogListener.cs:11-56` dosya dinleyicisi, 2 sn'lik gecikmeli flush zamanlayıcısı, `BlacklistedSources`; `:82-107` kaynak filtresi, anlık/yavaş flush ve dispose'ta flush.
- **Test yokluğu:** Klonda `test`/`spec` adlı dosya bulunmadı (`rg --files | rg -i 'test|spec'` boş); doğrulama, build betikleri ve topluluk kullanımına dayanıyor görünüyor. Bu raporda derleme çalıştırılmadı.

## Lisans ve kod alınabilir mi

- **Kod alınamaz.** Depo **LGPL-2.1-only** (`LICENSE`, `Directory.Build.props`, API). UW PolyForm-Noncommercial-1.0.0 kuralına göre LGPL kodu ne kopyalanabilir ne de türev bağımlılık olarak bağlanabilir; C# olsa bile kaynak/uyarlama kullanılmaz.
- Yalnız **fikir, mimari sınır, manifest/ayar davranışı, hata mesajı kalıbı ve iş akışı** incelenir; herhangi bir kavram UW'nin kendi Rust kodu olarak sıfırdan yazılır. Kaynak bağlantısı rapora yeterlidir; kod alıntılanmaz.

## UW'ye somut kazanç

- **`uw pack` / manifest bağımlılık grafiği (ROADMAP v0.5):** `BepInDependency` + `BepInIncompatibility` + `BepInProcess` üçlüsü, UW paket manifestine "hard/soft bağımlılık, sürüm aralığı, çakışma, hedef sürüm/profil" alanlarını tasarlamak için somut bir modeldir. `ModifyLoadOrder` + `LoadPlugins` akışındaki ayrımlar (aynı ID'nin en yeni sürümünü seçme, aralık dışı sürümü ayrı hata mesajıyla bildirme, geçersiz bağımlılığa bağlı paketi zincirleme atlama, tüm hataları tek listede toplama) `uw pack check`/`uw why` için test senaryosu tablosuna doğrudan çevrilebilir.
- **Açılış yaşam döngüsü ve preloader:** `uw_kitrun` ve gelecekteki native/ön-yükleme aşaması için "çekirdek kütüphane" ile "assembly öncesi patcher'lar" ayrımı, `BasePatcher.Initialize/Finalizer` + `PatcherContext` sözleşmesi ve hataların aşama aşama toplanıp loglanması referans olur. `Runtimes/Unity` altındaki platform başına manifest/profil düzeni "hedef platformu belirten paket" fikrini örnekler.
- **Ayar dosyası davranışı:** `ConfigFile`'ın bilinmeyen anahtarları `OrphanedEntries` olarak koruyup geri yazması ve değişince otomatik kaydetmesi; UW'de Studio mod ayarları / `.toml` benzeri proje ayarı yazılırken veri kaybını önleyen hazır bir sözleşmedir (kural 1). `SettingChanged`/`ConfigReloaded` olayları ayar panelinin canlı güncellenmesine örnektir.
- **Log desteği:** kaynak başına ad, dinleyici listesi, dosyaya gecikmeli flush ve kaynak kara listesi `uw log` / destek paketi / Studio günlük paneli için küçük ama olgun ayrıntılardır.

## Maliyet (gün)

- **Yalnız referans/tasarım: 1–2 gün.** Manifest bağımlılık kurallarını ve ayar/orphaned-entries davranışını UW terimleriyle bir tasarım notuna/test senaryosuna indirmek; kod yazılmaz, derleme yapılmaz.
- **Fikirlerin UW'ye uygulanması (sıfırdan Rust):** bağımlılık çözücü + hata biriktirme + testler ~3–5 gün; ayar dosyası koruma davranışı ~1–2 gün. LGPL nedeniyle kopyala-uyarla maliyeti yoktur/düşünülmez.

## Riskler ve tuzaklar

- **Lisans:** LGPL-2.1-only; kod kopyalama veya türev bağımlılık UW dağıtımıyla uyumsuz. En küçük kod parçası bile alınmaz.
- **Platform uyumu:** C#/.NET/Mono/Unity, Cecil metadata ve DLL hooking'e özgüdür; doğrudan aktarılabilir motor kodu yoktur. Buradaki değer yalnız politika ve veri modelidir.
- **Test yokluğu:** Depoda otomatik test projesi görünmüyor; davranışların doğruluğu bizim testlerimizle değil, yalnız tasarım okumasıyla çıkarılabilir.
- **Döngü davranışı:** `Utility.TopologicalSort` döngüde istisna fırlatır (`Utility.cs:142`); bu, per-eklenti hata biriktirme yolundan farklı olarak tüm `LoadPlugins` çağrısını `Execute` içindeki genel yakalayıcıya düşürebilir. UW'de döngü ayrı bir tanı olarak raporlanmalı, tüm yüklemeyi çökertmemelidir.
- **Sürüm semantiği tuzağı:** BepInEx 6'da düz sürüm artık tam eşleşmedir; `>=` eski davranış içindir (`Attributes.cs:130-134`). UW manifest sürüm aralığı tasarlanırken bu ayrım açıkça belgelenmelidir.
- **Patcher sıralaması eksik:** `AssemblyPatcher.cs:140` TODO'su patcher bağımlılık sırasının henüz uygulanmadığını söyler; bu kısmı "olgun çözüm" diye kopyalamayın.
- **Hareketli dal:** README BepInEx 6'yı bleeding-edge olarak sunar; 6.0.0 sürümü hızlı değişebilir. Yalnız kavram alınır.

## Öneri

**Al / uyarla değil — yalnız mimari referans (P1).** İlk somut adım: `uw pack`/manifest tasarımında BepInEx'in `ModifyLoadOrder` + `LoadPlugins` kurallarını (GUID tekilleştirme ve en yeni sürüm, hard/soft bağımlılık, semver aralığı, uyumsuzluk, zincirleme geçersiz bağımlılık, hata toplama) 8–10 satırlık bir test senaryosu tablosuna yazmak; ikinci adım olarak `ConfigFile.Reload/Save` orphaned-key davranışını UW ayar dosyası tasarım notuna eklemek. Kod ve bağımlılık alınmaz.
