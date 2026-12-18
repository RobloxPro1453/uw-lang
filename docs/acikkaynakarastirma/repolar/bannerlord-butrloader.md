# Bannerlord.BUTRLoader

> **Özet:** Bannerlord'un eski topluluk launcher eklentisi; repo arşivlenmiş ve README doğrudan yeni sürüm olarak BLSE'yi gösteriyor. Yeni entegrasyon değeri yok; yalnız launcher/mod-list UX'inin tarihsel kontrol listesi ve `DependedModuleMetadatas` örneği olarak okunur.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/BUTR/Bannerlord.BUTRLoader> |
| Son commit | 2024-07-01, `573076a` (GitHub API `pushed_at`: `2024-07-01T21:30:56Z`; `git log -1`: `2024-07-02 00:30:54 +0300`; `git ls-remote HEAD` aynı SHA) |
| Lisans | MIT — GitHub API `license.spdx_id: MIT`; klon `LICENSE:1-3` ("MIT License", Copyright 2020 Bannerlord's Unofficial Tools & Resources) |
| Klon | `_yerel/acikkaynakarastirma/repolar/bannerlord-butrloader/` — SHA `573076a188d29c40f3c18cada0499f46b8ec0dbb` (`git log -1`, dal `master`) |
| Dil / boyut | C# / .NET Framework (`net472`); 31 dosya, 6 C# (364 satır); `src/Bannerlord.BLSE` gitlink'i derin klonda boş (alt modül çekilmedi) |
| Öncelik | P2 — arşivli, bakımı durmuş; devamı BLSE. Tarihsel referans dışında iş çıkarmaz. |

## Ne yapar (kanıtlı)

**Arşiv ve devir durumu (kanıt):**

- GitHub API (`https://api.github.com/repos/BUTR/Bannerlord.BUTRLoader`, erişim 2026-12-18): `archived: true`, `fork: false`, `stargazers_count: 7`, açıklama "Extension of the Native Launcher for Bannerlord. Continued via BLSE."; `default_branch: master`.
- Klondaki `README.md:77`: "See [BLSE](https://github.com/BUTR/Bannerlord.BLSE#community-dependency-metadata) for a newer version!"
- Bu klon yalnız ince bir kabuk: çalışma ağacındaki 6 C# dosyasının tamamı `src/Bannerlord.BUTRLoader.AssemblyManager/` altında. `BLSE` çekirdeği `src/Bannerlord.BLSE` gitlink'inde (`git ls-tree HEAD src/Bannerlord.BLSE` → `160000 commit b402c5e30727d99ec64dd6664b21cc018dd76231`); `Bannerlord.BUTRLoader.AssemblyManager.csproj:41-48` hem `Bannerlord.BLSE.csproj` hem `Bannerlord.LauncherEx.csproj` projelerine referans veriyor; `:63-70` Release derlemesinde eski oyun sürümleri için `LauncherEx.dll`'lerini gömüyor. Derin klonda alt modül içeriği yok; bu rapor yalnız bu repodaki dosyaları ve README'yi kanıt sayar, BLSE'nin iç kodunu incelemez.

**Kodda kalan iş (kanıt):**

- `BUTRLoaderAppDomainManager.cs:19-61`: launcher için `AppDomainManager`; `InitializeNewDomain` içinde eski `Bannerlord.BUTRLoader.LauncherEx.dll` / `Shared.dll` dosyalarını siler, `TaleWorlds.MountAndBlade.Launcher.Library` yüklenince `Manager.Enable()` çağırır; yakalanmayan istisnaları `BUTRLoader_lasterror.log` dosyasına yazar (`:63-80`). Asıl özellikleri başlatan `Manager` BLSE tarafından gelir.
- `HarmonyFinder.cs:18-57`: `Modules/Bannerlord.Harmony` (ve `:58` sonrası Steam Workshop `2859188632`) altında `0Harmony.dll` arar; sonuçları `HarmonyDiscoveryResult` enum'uyla (`:6-16`: `ModuleMissing`, `ModuleSubModuleMissing`, `ModuleSubModuleCorrupted`, `ModuleVersionWrong`, `ModuleBinariesMissing`, `ModuleHarmonyMissing`, `UnknownIssue`) döndürür; bulunca `NtfsUnblocker.UnblockFile` çağırır.
- `NtfsUnblocker.cs:9-13`: Windows'ta `fileName:Zone.Identifier` Alternatif Veri Akışı'nı silerek indirilen DLL'lerin "bloklu" işaretini kaldırır.
- `ReflectionParser.cs:9-14`: Mono.Cecil ile bir DLL'in assembly sürümünü okur.
- `ModuleInitializer.cs:20-26,28-80+`: `[ModuleInitializer]` ile `AssemblyResolve` bağlar; Harmony modülü eksik, bozuk veya sürümü eskiyse kullanıcıya "Error from BLSE!" başlıklı mesaj gösterip `Environment.Exit(1)` yapar.

**README'deki özellik listesi (tarihsel kapsam; kodun çoğu artık BLSE'de):**

- BUTRLoader tarafı (`README.md:45-50`): **Interceptor** — `BUTRLoaderInterceptorAttribute` taşıyan sınıfta `void OnInitializeSubModulesPrefix()` ve `void OnLoadSubModulesPostfix()` imzalarını arar; başka dilde (Python/Lua) yazılmış SubModule'leri başlatabilmek için kanca. **LoadReferencesOnLoad** — `SubModule.xml`'e `<Tag key="LoadReferencesOnLoad" value="false" />` ekleyerek açık bağımlılık yüklemeyi kapatma.
- LauncherEx UI tarafı (`README.md:53-66`): Option Screen; Extended Sorting (topluluk metadata'sına göre sıralama, varsayılan açık); Scrollbar; Enable/Disable All Mods onay kutusu; Expanded Dependencies Hint; Issue Hint System (mod neden açılamıyor: yanlış bağımlılık sürümü, ikili uyumsuzluk); Compact Module List; Fix Common Issues (ana `/bin` içinde `0Harmony.dll` varsa silme önerisi); File Unblocking (DLL'lerin engelini kaldırma); Reset Module List (ham listeyi sıfırlayıp sıralama); Binary Compatibility Check (oyun sürümüyle ABI uyumsuzluğu); Import/Export Mod List (doğru yükleme sırası ve modül sürümleriyle dışa/içe aktarma; yanlış sürüm vurgulanır).
- Modcu metadata örneği (`README.md:78-96`): `<DependedModuleMetadatas>` altında `order` = `LoadBeforeThis` / `LoadAfterThis`, `optional` = `true|false`, `version` = `e1.0.0.0` / `e1.*` / `e1.0.*` / `e1.0.0.*`, `incompatible` = `true|false`.
- Test yok: klonda `tests/` veya test projesi bulunmuyor; `git log` yalnız derin klonun tek commit'ini gösteriyor. `build/common.props:5,14` oyun sürümünü `1.1.0`, ürün sürümünü `1.24.3` tutuyor; `changelog.txt:2-9` son kayıtlar "BLSE v1.3.6'nın BUTRLoader'a geri taşınması" ve "BUTRLoader'a BLSE geri taşındı".

## Lisans ve kod alınabilir mi

MIT (`LICENSE:1-3`, API `spdx_id: MIT`). UW'nin PolyForm-Noncommercial-1.0.0 kuralına göre MIT kod atıfla alınabilir. Ancak bu repodaki kod ya eski launcher kancası ya da BLSE'ye yönlendiren kabuk; **alınacak değerli bir kod yok**. BLSE alt modülü ayrı repodur ve kendi lisansı/yorumu ayrı raporda ele alınmalıdır; bu klonda alt modül içeriği bulunmadığından burada lisans iddiası yapılmaz. Öneri: kod kopyalama değil, yalnız README'deki özellik ve metadata alanlarını fikir/format olarak kullanmak.

## UW'ye somut kazanç

Bu repo yeni bir UW bileşenine doğrudan kaynak sağlamaz; RAPOR'daki "tarihsel referans" değeri doğrulanmıştır. Yine de tarihsel kontrol listesi şu işlere fikir verir:

- **UW Pack / Mod Merger manifesti ve ayrıştırma raporu:** `DependedModuleMetadatas` örneğindeki `order` (`LoadBeforeThis`/`LoadAfterThis`), `optional`, `version` jokerleri (`e1.*`, `e1.0.*`) ve `incompatible` alanları; "mod neden etkinleştirilemiyor?" sorusuna açıklayıcı neden (Issue Hint System) ve içe/içe aktarılan mod listesinde sürüm uyuşmazlığını vurgulama davranışı. Güncel ve daha eksiksiz uygulama BLSE olduğu için tasarım oradan alınmalı; BUTRLoader yalnız eski alan adlarının/migration ilişkisinin kaydıdır.
- **Studio / kurulum profili (gelecek):** "Fix Common Issues" (bilinen çakışan dosyayı tespit edip kullanıcıya sorarak kaldırma), "File Unblocking" (Windows'ta indirilen dosyanın `Zone.Identifier` engelini kaldırma), "Reset Module List" ve "Import/Export Mod List" davranışları tam olarak BLSE döneminden kalan launcher UX'idir. UW bugün kendi WarBand launcher'ına sahip olmadığından bu maddeler ancak ileride Studio'da mod-list/profil yönetimi yapılırsa kontrol listesi olur; şu an kod/ROADMAP değişikliği gerektirmez.
- **Çok dilli SubModule kancası (Interceptor):** UW'nin gelecekte Warband motorunu farklı dillerden/araçlardan başlatma senaryosu olursa "başlatma öncesi / tüm SubModule'ler yüklendikten sonra" iki aşamalı kanca örneği; güncel karşılığı yine BLSE'dedir.

## Maliyet (gün)

**0 gün (şimdilik geç).** Repo arşivli, çekirdek kod BLSE alt modülünde ve README yeni sürümü işaret ediyor; bu rapor dışında ayrı bir uygulama işi çıkarmak düşük değerli. İleride BLSE raporu yanında eski metadata alanlarını karşılaştırmak istenirse 0,5 günden az bir okuma yeterlidir.

## Riskler ve tuzaklar

- **Arşivli ve eski:** Son commit 2024-07-01; `build/common.props:5` oyun sürümü `1.1.0`. Yeni oyun sürümleriyle uyumluluk beklenmemeli.
- **Yanlış adres:** README `README.md:77` açıkça BLSE'ye yönlendiriyor; yeni işi bu repoya dayandırmak yanlış olur.
- **Alt modül boşluğu:** Derin klonda `src/Bannerlord.BLSE` gitlink'i çekilmedi; klon içindeki 6 dosyaya bakıp "BUTRLoader şunları yapıyor" demek yanıltıcı olur. Özellik listesinin kanıtı README'dir, çalışan kod değildir.
- **Lisans karışıklığı:** Bu repo MIT, ancak BLSE ayrı repodur; ikisinin lisansı karıştırılmamalı.
- **Test yok:** Klonda test yoktur; davranış iddiaları eski README'ye dayanır.

## Öneri

**Şimdilik geç / yalnız tarihsel referans (P2).** İlk somut adım (isterseniz tek seferlik): BLSE raporu okunurken `DependedModuleMetadatas` eski alan adları (`LoadBeforeThis`/`LoadAfterThis`, `e1.*` jokerleri, `incompatible`) ile UW manifest taslağındaki alanların eşleme tablosuna yalnız "eski sürüm uyumluluğu" satırı eklenir; bunun dışında kod veya ROADMAP işi açılmaz.
