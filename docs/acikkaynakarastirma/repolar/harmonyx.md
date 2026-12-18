# HarmonyX

> **Özet:** .NET/Mono metotlarını çalışma zamanında saran Harmony 2 çatalı (MonoMod.RuntimeDetour tabanlı); asıl değeri **sahip (owner) kimliği + öncelik + before/after bağımlılıkları + deterministik döngü kırma + JSON patch raporu** modelidir. UW hook zincirleri için birebir kavramsal referanstır; MIT lisanslıdır, ancak C# kodundan çok fikri ve test senaryoları alınır (P1).

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/BepInEx/HarmonyX> |
| Son commit | 2026-07-08, kısa `217cc40` (`git log -1`: `2026-07-08 09:12:17 +0200`; GitHub API `pushed_at=2026-07-08T07:12:17Z`, `archived=false`; erişim 2026-12-18) |
| Lisans | **MIT** — GitHub API `license.spdx_id="MIT"`; `LICENSE` (MIT, Copyright (c) 2020 BepInEx) ve `LICENSE.Harmony` (MIT, Copyright (c) 2017 Andreas Pardeike); `Harmony/Harmony.csproj:14` `<PackageLicenseFile>LICENSE</PackageLicenseFile>` |
| Klon | `_yerel/acikkaynakarastirma/repolar/harmonyx/` — SHA `217cc408cc3909ee67c727a2d782bede84f6c2b1` (`git log -1`, tam klon `--depth 1`) |
| Dil / boyut | C# / .NET (HarmonyX 2.16.1, MonoMod.RuntimeDetour 25.3.5); klonda 141 dosya, 123 `.cs`, **26.837 satır C#** (testler dahil), 3 `.csproj` (`Harmony`, `HarmonyTests`, `TestLibrary`); `HarmonyTests` altında 60 `.cs`, **223 `[Test]`/`[Fact]`/`[Theory]`/`[TestMethod]` özniteliği** |
| Öncelik | **P1** — hook çakışma/öncelik/sahip ve patch raporu tasarımı için değerli; doğrudan Rust bağımlılığı değil |

## Ne yapar (kanıtlı)

- **Çalışma zamanı patch türleri ve işlemci:** `Harmony/Public/Patch.cs:130-172` `PatchInfo` içinde `prefixes`, `postfixes`, `transpilers`, `finalizers`, `ilmanipulators` dizileri ve `Debugging`/`DebugEmitPaths`; `:185-255` sahip (`owner` = Harmony ID) bazında ekleme/çıkarma metotları. `Harmony/Public/PatchProcessor.cs:142-167` `Patch()` kilit altında patch'leri `original.ToPatchInfo()` üzerine ekleyip `PatchFunctions.UpdateWrapper` ile sarmalayıcıyı üretir ve `PatchManager.AddReplacementOriginal` ile kaydeder; `:134-137` tüm patch'lenmiş orijinalleri döndürür; `:174-195` `Unpatch(type, harmonyID)` ile tür ve/veya sahip bazında geri alır.
- **Nitelik tabanlı toplu patch ve geri alma:** `Harmony/Public/Harmony.cs:98-139` `PatchAll()` / `PatchAll(Assembly)` / `PatchAll(Type)`; `:248` `UnpatchID`, `:272-281` `UnpatchAll` (uyarı loglar; `HarmonyGlobalSettings.DisallowLegacyGlobalUnpatchAll` ile eski global davranış kapatılabilir); `:21-26` `HARMONY_DEBUG` ortam değişkeni/`DEBUG` bayrağı. `Harmony/Public/PatchClassProcessor.cs:85-110` `[HarmonyPatch]` sınıflarını işleyip `TargetMethod`/`TargetMethods`/`HarmonyPatchAll` ile toplu patch üretir; `:124-132` sınıf düzeyinde unpatch; `ReversePatch` desteği (`:137-161`) vardır.
- **Patch metadata modeli:** `Harmony/Public/HarmonyMethod.cs:10-75` her patch için `method`, `category`, `declaringType`, `methodType`, `priority` (varsayılan -1), `before` ve `after` (Harmony ID dizileri), `reversePatchType`, `debug`, `debugEmitPath`, `nonVirtualDelegate`, `wrapTryCatch`, `optional` alanları. `Harmony/Public/Priority.cs:5-39` sabitleri: `Last=0`, `VeryLow=100`, `Low=200`, `LowerThanNormal=300`, `Normal=400`, `HigherThanNormal=500`, `High=600`, `VeryHigh=700`, `First=800`.
- **Deterministik patch sıralayıcı (döngü kırma):** `Harmony/Internal/PatchSorter.cs:21-36` önce tüm patch'ler için `before`/`after` sahip ilişkilerini çift yönlü bağlar, sonra öncelik/indekse göre sıralar. `:49-93` kuyruğu sırayla işler; `after` bağımlılığı çözülmemiş patch'leri bekleme listesine alır, hiçbiri çözülmezse döngü vardır ve `CullDependency()` çağrılır; sonuç önbelleğe alınır. `CullDependency` (`:110-136`) "bekleme listesi zaten öncelik sıralı" mantığıyla **en az önemli patch'in çözülmemiş bağımlılığını siler** ve debug modunda "Breaking dependence between ..." loglar. Yani döngü çökertmez; öncelik sırasına göre deterministik olarak bir kenarı koparır.
- **Patch kaydının serileştirilmesi (rapor modeli):** `Patch.cs:18` `PatchInfoSerialization`; `Harmony/Public/PatchJsonConverter.cs` `System.Text.Json` ile her patch için `index`, `debug`, `owner`, `priority`, `methodToken`, `moduleGUID`, `after`, `before` alanlarını yazar/okur (modern `NETSTANDARD`/`NET5_0_OR_GREATER` hedeflerinde; eski hedeflerde BinaryFormatter yolu vardır). `HarmonyTests/Extras/PatchSerialization.cs:11-73` beklenen JSON'u birebir doğrular ve geri okumada `owner`, `priority`, `before`, `after`, `debug`, `PatchMethod` eşleşmesini test eder.
- **İşbirliği ve genişletilebilirlik:** README'ye göre MonoMod.RuntimeDetour ile tam interop, iki kütüphanenin patch'leri bir arada yaşayabilir; native (extern) metot yamalama ve IL2CPP gibi başka hedeflere genişletilebilme iddia edilir. `Harmony/Harmony.csproj:4` hedefleri `net35;net452;netstandard2.0`; `:60` `MonoMod.RuntimeDetour` bağımlılığı. `HarmonyTests/HarmonyTests.csproj:4` test hedefleri `net35;net452;net48;netcoreapp3.1;net5.0`…`net10.0`, test çatısı NUnit 3.14 + Microsoft.NET.Test.Sdk 17.12 (`:33-42`).
- **Test kapsamı:** `HarmonyTests/Patching/PatchSorting.cs:21-90` aynı öncelikte indeks sırası, tüm öncelik sabitleri, `before`+öncelik ve `after`+öncelik senaryolarını doğrular; ayrıca `Exceptions`, `FinalizerPatches`, `GenericsPatches`, `ILManipulators`, `NativeDetourPatches`, `StaticPatches`, `Transpiling`, `ValueTypes` gibi 20+ test dosyası ve `ReversePatching/` dizini vardır. Klon içi test sayımı 223 öznitelik; çalıştırma bu raporda yapılmamıştır.

## Lisans ve kod alınabilir mi

- **Alınabilir (MIT, atıfla).** `LICENSE` ve `LICENSE.Harmony` MIT metnidir; API de MIT der. Kod kopyalanır/uyarlanırsa telif ve izin bildirimi ile kaynak bağlantısı dosya başına/commit'e konur.
- Pratikte C# kodu Rust'a doğrudan taşınamaz; MIT kopyalama izni daha çok küçük algoritma parçası/test senaryosu birebir alınacaksa geçerlidir. UW için öneri kodu değil **davranış sözleşmesini** (owner/priority/before/after/döngü kırma/JSON raporu) sıfırdan Rust yazmaktır.

## UW'ye somut kazanç

- **Hook zinciri / patch çakışma modeli:** `crates/uw_patch` ve `hooks.toml`/`override script.*`/`native()` noktalarında birden çok mod aynı hedefe bağlandığında HarmonyX'in modeli doğrudan uygulanabilir: her patch için **sahip = paket ID**, **öncelik sabitleri**, **before/after sahip listeleri**, tür (prefix/suffix/wrap/replace/transform), opsiyonel/eksik hedef toleransı. Deterministik sorter fikri, modlar arası sıra bağımlılığı döngüsünde tüm derlemeyi çökertmek yerine önceliğe göre kenar kırıp kullanıcıya uyarı göstermeye temel olur.
- **`uw graph` / Studio hook çakışma paneli / destek paketi:** `PatchInfo` JSON'u (`owner`, `priority`, `before`, `after`, hedef yöntem kimliği, modül sürümü) aktif hook zincirinin makine-okunur dökümü için örnek şemadır. UW'de her hook için kaynak paket, satır, öncelik, türetilen sıra ve çakışma uyarısı bu alanlarla raporlanabilir; Studio'da hook zinciri görünümü için "owner/priority/before/after" sütunları önerilir.
- **Geri alma ve izolasyon:** `UnpatchID`/`UnpatchAll` ve `optional` bayrağı; UW'de bir paket devre dışı bırakıldığında yalnız o sahibin hook'larının kaldırılması (mikro simülasyon/önizleme), hedefi olmayan opsiyonel hook'un hata sayılmaması için referanstır. `HarmonyGlobalSettings` ile eski tehlikeli davranışı kapatma fikri, UW'de uyumluluk bayrakları için örnektir.
- **Test senaryoları:** `PatchSorting.cs`'deki dört senaryo (aynı öncelik, tüm öncelikler, before+öncelik, after+öncelik) ve `PatchSerialization` round-trip'i UW hook sıralayıcısı için doğrudan kabul testi tablosuna çevrilebilir; döngü ve eksik sahip vakaları eklenir.

## Maliyet (gün)

- **Yalnız referans + tasarım/test tablosu: 1–2 gün.** HarmonyX sorter/JSON rapor modelini okuyup UW hook zinciri için owner/priority/before/after sözleşmesini ve 6–10 kabul senaryosunu yazmak; kod alınmaz.
- **UW'de sıfırdan Rust uygulaması (sorter + JSON rapor + hata/uyarı):** ~2–4 gün + mevcut hook testlerine entegrasyon. C# kodu uyarlama maliyeti yoktur; .NET çalıştırma ortamı eklenmez.

## Riskler ve tuzaklar

- **Sessiz döngü kırma:** `CullDependency` en az önemli patch'in bağımlılığını yalnız debug loguyla siler (`PatchSorter.cs:110-136`); deterministiktir ama kullanıcı fark etmeyebilir. UW'de aynı davranış seçilirse "uyarı + hangi kenarın koptuğu" görünür olmalı, sessiz olmamalıdır.
- **Varsayılan öncelik:** `HarmonyMethod.priority` varsayılanı `-1`'dir (`HarmonyMethod.cs:38`), sabitler ise 0–800 arasıdır; bu ayrım yanlış okunursa sıralama sürprizleri doğar. UW'de açık bir varsayılan öncelik (ör. `Normal`) ve doğrulama tanımlanmalıdır.
- **Platform bağımlılığı:** .NET/Mono dynamic IL ve MonoMod.RuntimeDetour tabanlıdır; Warband script hook'larının semantiği farklıdır. Patch türleri (prefix/postfix/transpiler) doğrudan karşılık gelmez; yalnız sıralama/sahip/rapor modeli alınır.
- **Eski framework ve serileştirme:** Bazı hedeflerde BinaryFormatter yolu vardır; JSON davranışı `NETFRAMEWORK` dışındaki testlerde doğrulanır. Güvenlik/kırılganlık nedeniyle eski serileştirme yolu taklit edilmemelidir.
- **Bakım hızı:** Son commit 2026-07-08'dir (bu taramada 2026-12-18); BepInEx'in bleeding-edge dalıyla uyumlu olabilir ama sık sürüm değişimi riski vardır. Ayrıca depo lisans dosyaları iki ayrı MIT telifi içerir; kopyalamada ikisi de korunmalıdır.

## Öneri

**Yalnız referans (P1); kod kopyalama yok, fikirler sıfırdan Rust.** İlk somut adım: `uw_patch`/hook zinciri için `HarmonyX`'in sahip+öncelik+before/after modelini ve dört `PatchSorting` senaryosunu artı döngü/eksik-hedef vakalarını kapsayan kısa bir tasarım notu ve kabul testi listesi yazmak; bu modeli `uw graph` veya Studio hook panelinde `owner / priority / before / after / resolved-order` sütunlarıyla raporlamak. MonoMod/IL uygulama ayrıntılarına girilmez; C# bağımlılığı eklenmez.
