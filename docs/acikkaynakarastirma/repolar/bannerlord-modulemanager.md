# Bannerlord.ModuleManager

> **Özet:** Bannerlord modüllerinin bağımlılık, yükleme sırası, sürüm aralığı ve uyumsuzluk kurallarını çözen MIT lisanslı küçük C# kütüphanesi; UW Pack manifest/çakışma çözümleyicisi için doğrudan uyarlanabilir bir algoritma ve tanılama sözlüğüdür.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/BUTR/Bannerlord.ModuleManager> |
| Son commit | 2026-10-26, `b87576c` (`ungh.cc` `pushedAt=2026-10-26T19:44:27Z`; `commits.atom` 2026-10-26T19:45:37Z; `git log -1` 2026-10-26 21:45:37 +0200) |
| Lisans | MIT — GitHub repo sayfası `license.spdxId=MIT`; klonda `LICENSE` (Copyright 2021 Bannerlord's Unofficial Tools & Resources) |
| Klon | `_yerel/acikkaynakarastirma/repolar/bannerlord-modulemanager/` — SHA `b87576c49527e34233bdb02dd14c92e817fcfd52` (`git log -1`; `master`) |
| Dil / boyut | C# (.NET) — 47 dosya, 0,29 MB; 29 `.cs`, 1 `.sln`; 4 test dosyası (23 `[Test...]` özniteliği) |
| Öncelik | P0 — MIT lisanslı, küçük ve UW Pack manifest bağımlılık çözümü + `uw check` tanılamalarını doğrudan hızlandırıyor |

> **Web doğrulaması (erişim 2026-12-18):** GitHub REST `api.github.com/repos/BUTR/Bannerlord.ModuleManager` bu oturumda HTTP 403 (rate limit) döndü. Repo varlığı ve arşiv durumu GitHub HTML sayfasından (HTTP 200, `isArchived=false`, `defaultBranch=master`), lisans HTML içindeki `"license":{"spdxId":"MIT"}` alanından, son push `ungh.cc/repos/BUTR/Bannerlord.ModuleManager` aynasından, commit kimliği klon + `commits.atom`dan doğrulandı.

## Ne yapar (kanıtlı)

- **Deterministik topolojik sıralama:** `src/Bannerlord.ModuleManager/ModuleSorter.cs` içinde `Sort` önce yüklenecek modülleri `AreDependenciesPresent` ile süzer, resmi modülleri öne alır ve kalanları alfanümerik karşılaştırıcıyla (`AlphanumComparatorFast`) sıralar; ardından `TopologySort`/`Visit` DFS ile bağımlılıkları önce ekler. `ModuleSorterOptions` (`SkipOptionals`, `SkipExternalDependencies`) sıralamayı değiştirir.
- **Bağımlılık indeksi:** `src/Bannerlord.ModuleManager/ModuleDependencyIndex.cs` aynı listeyi bir kez indeksler: ID→ilk modül sözlüğü, `LoadAfterThis` bildiren modüllerin ters indeksi ve modül başına önbelleklenmiş `LoadBeforeThis` metadata dizisi. `GetDirectDependencies` hem “şunlara bağımlıyım” hem “benden sonra yüklenmeli” kenarlarını birleştirir; böylece sıralama ve doğrulama O(n²) list aramalarından kurtulur.
- **Doğrulama bağlamı ve döngü koruması:** `src/Bannerlord.ModuleManager/ModuleValidationContext.cs` modülleri ID ile arar, uyumsuzluk beyanlarını ters indeksler ve her modülün geçerliliğini bir kez hesaplar. Yorumda açıkça yazdığı gibi 3+ modüllü bağımlılık döngüsünde özyineleme taşmasına karşı “şu an doğrulanıyor” durumunu `null` ile işaretler; ilgili test `ModuleValidationContextTests.cs` içindeki `ValidateModule_DependencyCycleOfThree_ReportsInsteadOfOverflowing`.
- **Ayrıntılı tanılama sözlüğü (v2 issue kayıtları):** `src/Bannerlord.ModuleManager.Models/Issues/ModuleIssueV2.cs` eksik unversioned/versiyonlu/aralıklı/BLSE bağımlılığı, bağımlılığın kendi eksikleri, sürüm çok düşük / aralık altı / aralık üstü, uyumsuz mod seçili, “bağımlı + incompatible” çelişkisi, `LoadBeforeThis` + `LoadAfterThis` çelişkisi, döngü, yanlış yükleme sırası, ID/ad eksikliği gibi durumları ayrı kayıt tipleriyle döndürür. Eski `ModuleIssue` API'si de duruyor (`ModuleUtilities.cs`).
- **`SubModule.xml` modeli ve kuralları:** `src/Bannerlord.ModuleManager.Models/ModuleInfoExtended.cs` `DependedModules`, `ModulesToLoadAfterThis`, `IncompatibleModules`, `DependedModuleMetadatas` (`order`, `version`, `optional`, `incompatible`), `RequiredGameVersion` ve `SubModules` alanlarını XML'den okur; `ApplicationVersion`/`ApplicationVersionRange` `v`/`e` önekli sürümleri ve aralıkları ayrıştırır/karşılaştırır.
- **Etkinleştirme/devre dışı bırakma yayılımı:** `ModuleUtilities.EnableModule` / `DisableModule` seçili ve devre dışı kümelerini bağımlılık/uyumsuzluk kenarları üzerinden günceller; testlerde (`ModuleStorageTests`, `ModuleDependencyIndexTests`) rastgele listelerle referans uygulamaya karşı eşdeğerlik doğrulanır.
- **Dağıtım:** README C# NuGet paketlerinin yanında `DotNetJS` ile WASM/JS sürümü ve TS bildirimlerini listeler; ancak klonda JS/TS kaynak klasörü yoktur, bu iddia yalnız README ve paket bağlantıları düzeyindedir.

## Lisans ve kod alınabilir mi

- **MIT — kod alınabilir (atıfla).** Klondaki `LICENSE` MIT şartlarını taşır; GitHub sayfası `spdxId=MIT`. Bazı C# kaynak dosyalarında ayrıca MIT başlığı vardır (`ModuleDependencyIndex.cs`, `ModuleValidationContext.cs`).
- Rust'a taşırken algoritma ve tanılama kayıtları birebir yeniden yazılsa bile kaynak atfı (`BUTR/Bannerlord.ModuleManager`, MIT, commit `b87576c`) ve lisans bildirimi commit/dosya başında korunmalı. Kod parçası kopyalanırsa MIT telif metni eklenmeli.

## UW'ye somut kazanç

- **`uw_pack` / manifest bağımlılık çözümleyici:** Modüller arası `depends`, `loadAfter`/`loadBefore`, `optional`, `incompatible`, sürüm aralığı ve döngü kurallarını tek bir tipli çözümleyicide toplar; belirsiz “liste sırası” yerine deterministik sıra üretir. `Kararname — Maksimum kapsam` gereği yalnız temel sıralama değil, **tüm** tanılama kayıtları (eksik bağımlılık, ters sıra, döngü, çakışma, sürüm aralığı) ilk sürümden itibaren kapsanmalı.
- **`uw check` / `uw explain`:** Her sorun için makinece okunur kod + kaynak modül + hedef modül + beklenen/mevcut sürüm yapısı üretir; Studio manifest panelinde “neden bu sırada / neden seçilemez” açıklamasını besler.
- **Test korpusu:** `ModuleTemplates` + rastgele eşdeğerlik testleri ve 3 modüllü döngü testi Rust testlerine birebir senaryo olarak uyarlanabilir.

## Maliyet (gün)

**~4 gün.** Çekirdek sıralama + indeks + döngü koruması 1 gün; sürüm/aralık ayrıştırma ve tanılama kayıtlarının Rust tiplerine taşınması 1,5 gün; `uw_pack`/`uw check` entegrasyonu ve CLI çıktısı 1 gün; testlerin referans senaryolarla eşlenmesi 0,5 gün. C# bağımlılığı yoktur, saf algoritma + modeldir.

## Riskler ve tuzaklar

- Bannerlord'a özgü XML alan adları ve `BLSE.LoadingInterceptor` / `BLSE.AssemblyResolver` gibi özel durumlar UW manifestine olduğu gibi taşınmamalı; UW kendi alan adlarını tanımlayıp yalnız davranışı almalı.
- Eski `ModuleIssue` ile yeni `ModuleIssueV2` API'leri aynı anda yaşıyor; port ederken hangi sözleşmenin esas alınacağı seçilmeli (v2 kayıtları daha ayrıntılı).
- `ModuleInfoExtended.FromXml` bazı alanları gevşek ayrıştırır (ör. `optional`/`incompatible` metin bayrağı, eksik/bozuk sürümde `Empty`); UW tarafında doğrulama ayrı bir katmanda sıkı tutulmalı, sessiz varsayılanlara güvenilmemeli.
- `AlphanumComparatorFast` sıralaması ve “resmi önce, ID azalan” bağlayıcı kuralı test edilmiştir; UW kendi sırasını seçerse referans testlerin beklediği listeleri gözden geçirmeli.
- Yalnız `master` dalının son commit'i incelendi; eski sürümlerin davranış farkları ayrıca kontrol edilmedi.

## Öneri

**Uyarla (MIT, atıfla Rust'a port).** İlk somut adım: `uw_pack`/manifest çözümleyicisi için `ModuleSorter` + `ModuleDependencyIndex` davranışını (resmi önce + alfanümerik sıra, `SkipOptionals`/`SkipExternalDependencies`, `LoadBeforeThis`/`LoadAfterThis` birleşimi) küçük bir Rust modülü ve testi olarak kurmak; hemen ardından 3 modüllü döngü ve “bağımlı + incompatible” senaryolarını regresyon testi yapmak.
